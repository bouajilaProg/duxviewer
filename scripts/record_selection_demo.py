#!/usr/bin/env python3
"""Capture real selections, then render a 38-second voiced product demo.
Requires Hyprland, grim, ydotool, wl-paste, ffmpeg and Pillow.
Run with the built desktop app visible at 1280x800; start at 01-guide.md.
"""
import argparse
import io
import json
import math
from pathlib import Path
import subprocess
import time
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
FPS = 20
SCENES = [
    ('Markdown', 'Code, with its indentation.', (26, 307), (275, 330)),
    ('Plain text', 'Keep the leading spaces.', (28, 219), (322, 219)),
    ('PDF', 'Take the sentence you need.', (142, 532), (583, 532)),
    ('Word', 'The same select-and-copy flow.', (174, 407), (418, 407)),
]

def run(*args):
    return subprocess.check_output(args, stderr=subprocess.DEVNULL)

def key(*codes):
    run('ydotool', 'key', *codes)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--audio', type=Path, required=True)
    parser.add_argument('--output', type=Path, default=ROOT/'assets/demo-selection.mp4')
    args = parser.parse_args()
    clients = json.loads(run('hyprctl', 'clients', '-j'))
    app = next(c for c in clients if c['class'] == 'dev.duxviewer.DuxViewer')
    if app['size'] != [1280, 800]:
        raise SystemExit('Resize DuxViewer to 1280x800 before recording.')
    ax, ay = app['at']
    geom = f'{ax},{ay} 1280x800'
    def move(point):
        run('hyprctl', 'dispatch', 'movecursor', str(ax+round(point[0])), str(ay+round(point[1])))
    fonts = {s: ImageFont.truetype('/usr/share/fonts/TTF/DejaVuSans.ttf', s) for s in (18, 22, 26, 38)}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    raw = args.output.with_suffix('.silent.mp4')
    encoder = subprocess.Popen(['ffmpeg', '-v', 'error', '-y', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', '1440x1020', '-r', str(FPS), '-i', '-', '-c:v', 'libx264', '-preset', 'veryfast', '-crf', '19', '-pix_fmt', 'yuv420p', str(raw)], stdin=subprocess.PIPE)
    evidence = []
    previous_cursor = json.loads(run('hyprctl', 'getoption', 'cursor:invisible', '-j'))['int']
    run('hyprctl', 'keyword', 'cursor:invisible', '1')
    expected = ['    let topic = \"field notes\";\n    let ready = true;', '    detail: keep the leading spaces', 'Select the sentence you need.', 'Select the sentence you need.']
    try:
        for scene, (name, subtitle, start, end) in enumerate(SCENES):
            if scene:
                key('56:1', '106:1', '106:0', '56:0')
                time.sleep(.6)
            copied = ''
            move((1000, 680))
            for frame in range(9*FPS):
                tick = time.monotonic()
                t = frame/FPS
                # Ease the pointer into position, then make a real drag selection.
                if t < 1.6:
                    p = min(1, t/1.3); p = p*p*(3-2*p)
                    pointer = (1000+(start[0]-1000)*p, 680+(start[1]-680)*p)
                elif t < 2.8:
                    p = (t-1.6)/1.2
                    pointer = (start[0]+(end[0]-start[0])*p, start[1]+(end[1]-start[1])*p)
                else:
                    pointer = end
                move(pointer)
                if frame == 32:
                    run('ydotool', 'click', '0x40')
                if frame == 56:
                    run('ydotool', 'click', '0x80')
                if frame == 70:
                    key('29:1', '46:1', '46:0', '29:0')
                    time.sleep(.1)
                    copied = run('wl-paste', '--no-newline').decode()
                    if copied != expected[scene]:
                        raise RuntimeError(f'Clipboard did not match the intended selection in {name}')
                    evidence.append({'format':name, 'copied':copied})
                shot = Image.open(io.BytesIO(run('grim', '-g', geom, '-t', 'png', '-'))).convert('RGB')
                canvas = Image.new('RGB', (1440,1020), '#eeeae1')
                d = ImageDraw.Draw(canvas)
                d.text((80,24),'DuxViewer',font=fonts[26],fill='#24241f')
                d.text((350,28),'SELECT. COPY. KEEP READING.',font=fonts[18],fill='#55554d')
                d.text((1230,28),f'0{scene+1} / 04',font=fonts[18],fill='#55554d')
                canvas.paste(shot,(80,78))
                d = ImageDraw.Draw(canvas)
                # Explicitly requested custom cursor: white arrow, charcoal edge.
                x,y = 80+pointer[0],78+pointer[1]
                if 1.6 <= t < 1.95:
                    radius=12+55*(t-1.6)
                    d.ellipse((x-radius,y-radius,x+radius,y+radius),outline='#b8860b',width=3)
                points=[(x,y),(x+2,y+28),(x+9,y+21),(x+16,y+34),(x+22,y+31),(x+15,y+18),(x+26,y+17)]
                d.polygon(points,fill='white',outline='#24241f',width=2)
                # Short horizontal reveal gives each format a crisp arrival.
                d.rectangle((80,900,80+int(140*min(1,t/.18)),906),fill='#b8860b')
                d.text((80,923),name,font=fonts[38],fill='#24241f')
                d.text((365,925),subtitle,font=fonts[22],fill='#24241f')
                if copied:
                    d.rectangle((365,960,1360,1002),fill='#fff8df')
                    text = copied.replace('\n','  /  ').expandtabs(4)
                    d.text((380,969),'Copied: '+text[:87],font=fonts[18],fill='#24241f')
                d.rectangle((80,1012,80+int(1280*(scene*9+t)/38),1017),fill='#b8860b')
                encoder.stdin.write(canvas.tobytes())
                time.sleep(max(0,1/FPS-(time.monotonic()-tick)))
        for frame in range(2*FPS):
            canvas=Image.new('RGB',(1440,1020),'#eeeae1'); d=ImageDraw.Draw(canvas)
            d.rectangle((630,405,810,411),fill='#b8860b')
            d.text((720,470),'DuxViewer',anchor='mm',font=fonts[38],fill='#24241f')
            d.text((720,530),'Markdown · TXT · PDF · Word',anchor='mm',font=fonts[26],fill='#24241f')
            encoder.stdin.write(canvas.tobytes())
    finally:
        run('hyprctl', 'keyword', 'cursor:invisible', str(previous_cursor))
        encoder.stdin.close()
        encoder.wait()
    if encoder.returncode:
        raise SystemExit('Video encoding failed')
    args.output.with_suffix('.evidence.json').write_text(json.dumps(evidence,indent=2))
    subprocess.run(['ffmpeg','-v','error','-y','-i',str(raw),'-i',str(args.audio),'-map','0:v','-map','1:a','-c:v','copy','-c:a','aac','-b:a','192k','-t','38','-movflags','+faststart',str(args.output)],check=True)
    raw.unlink()
    print(args.output)

if __name__ == '__main__':
    main()
