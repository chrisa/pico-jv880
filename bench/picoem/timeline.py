#!/usr/bin/env python3
"""Build a standalone timeline from the emulator's Chrome trace files."""
import json
import os
from pathlib import Path

tones = 4 * int(os.environ.get("JV_PCM_CHORD_NOTES", 4))
stem = "out/pcm-timeline" + {16: "", 28: "-full"}.get(tones, f"-{tones}")
traces = [json.loads(Path(f"out/pcm-timeline-{n}.json").read_text())
          for n in ((14, 16) if tones == 16 else (tones,))]
page = r'''<!doctype html>
<meta charset="utf-8">
<title>PCM core utilization</title>
<style>
body{font:15px system-ui,sans-serif;color:#183044;background:#f5f7fa;margin:32px auto;max-width:1200px;padding:0 20px}h1{font-size:28px}p{line-height:1.5;max-width:1050px}.card{background:white;border:1px solid #dbe1e8;border-radius:10px;margin:24px 0;padding:22px}.controls{display:flex;gap:20px;align-items:center;flex-wrap:wrap}input{flex:1;min-width:240px}svg{width:100%;display:block}.legend{display:flex;flex-wrap:wrap;gap:16px;font-size:13px}.swatch{width:12px;height:12px;display:inline-block;margin-right:5px}table{border-collapse:collapse;font-size:14px;margin:12px 0}td,th{text-align:right;padding:7px 14px;border-bottom:1px solid #e3e8ee}th:first-child,td:first-child{text-align:left}.muted{color:#536779;font-size:13px}a{color:#245fa3}select{padding:6px}
</style>
<h1>PCM core utilization</h1>
<p>Each row shows one emulated M33 core. Colored bars mark work, while gray bars mark idle polling, waiting for the other core, or waiting for the next audio deadline. Hover over a bar for its duration. Vertical lines are the 31.25 µs audio deadlines at 400 MHz.</p>
<p class="muted">These runs include the render pipeline and a simulated 32 kHz schedule. SPI, MIDI traffic and actual PIO submission are excluded. Phase stores add a small amount of instrumentation overhead. Utilization means time outside the marked waits. Core 1's short dispatch work is grouped with its idle or voice phase.</p>
<div class="legend" id="legend"></div><div id="cards"></div>
<script>
const traces=__DATA__;
const colors={'Preparation':'#517fb7','Effects':'#9b62b5','Voices':'#168a7f','Mix':'#cb8a27','Report':'#477092','Idle':'#e3e8ef','Join wait':'#aeb9c7','Pacing wait':'#f0f2f5'};
const waits=new Set(['Idle','Join wait','Pacing wait']);
for(const [name,color] of Object.entries(colors)){const span=document.createElement('span');const swatch=document.createElement('i');swatch.className='swatch';swatch.style.background=color;span.append(swatch,document.createTextNode(name));document.querySelector('#legend').append(span)}
const ns='http://www.w3.org/2000/svg';
function el(tag,attrs={},txt){const e=document.createElementNS(ns,tag);for(const [k,v] of Object.entries(attrs))e.setAttribute(k,v);if(txt!==undefined)e.textContent=txt;return e}
for(const trace of traces){
 const events=trace.traceEvents.filter(e=>e.ph==='X');
 const end=Math.max(...events.map(e=>e.ts+e.dur));
 const card=document.createElement('section');card.className='card';
 card.innerHTML=`<h2>${trace.slots} tones</h2><p class="muted">Scheduling quantum ${trace.quantum} cycles · captured ${(end/1000).toFixed(3)} ms · <a href="pcm-timeline-${trace.slots}.json">Chrome / Perfetto trace JSON</a></p>`;
 let rows='';for(let core=0;core<2;core++){const own=events.filter(e=>e.tid===core);const duration=n=>own.filter(e=>e.name===n).reduce((s,e)=>s+e.dur,0);const busy=own.filter(e=>!waits.has(e.name)).reduce((s,e)=>s+e.dur,0);rows+=`<tr><td>Core ${core}</td><td>${(busy/end*100).toFixed(1)}%</td><td>${duration('Effects').toFixed(1)} µs</td><td>${duration('Voices').toFixed(1)} µs</td><td>${duration(core?'Idle':'Join wait').toFixed(1)} µs</td><td>${duration('Pacing wait').toFixed(1)} µs</td></tr>`}
 card.innerHTML+=`<table><tr><th>Core</th><th>Utilization</th><th>Effects</th><th>Voices</th><th>Idle / join</th><th>Pacing</th></tr>${rows}</table><div class="controls"><label>Window <select><option>62.5</option><option>125</option><option selected>250</option><option>500</option><option value="${end}">All</option></select> µs</label><input type="range" min="0" max="${end}" value="0" step="0.25" aria-label="Start time"><output></output></div>`;
 const svg=el('svg',{viewBox:'0 0 1120 210',role:'img','aria-label':`${trace.slots} tone timeline for both cores`});card.append(svg);document.querySelector('#cards').append(card);
 const range=card.querySelector('input'),zoom=card.querySelector('select'),output=card.querySelector('output');
 function draw(){svg.replaceChildren();const window=Math.min(+zoom.value,end);range.max=Math.max(0,end-window);const start=Math.min(+range.value,+range.max);output.textContent=`${start.toFixed(2)}–${(start+window).toFixed(2)} µs`;const x=t=>90+(t-start)/window*1010;
 for(let core=0;core<2;core++){let y=40+core*72;svg.append(el('text',{x:0,y:y+26,'font-size':15,fill:'#183044'},`Core ${core}`));svg.append(el('rect',{x:90,y,width:1010,height:44,fill:'#f8fafc'}));for(const e of events){if(e.tid!==core||e.ts+e.dur<=start||e.ts>=start+window)continue;let left=x(Math.max(start,e.ts)),right=x(Math.min(start+window,e.ts+e.dur));const rect=el('rect',{x:left,y,width:Math.max(.3,right-left),height:44,fill:colors[e.name]});rect.append(el('title',{},`${e.name}\n${e.ts.toFixed(3)}–${(e.ts+e.dur).toFixed(3)} µs\n${e.dur.toFixed(3)} µs (${Math.round(e.dur*400)} cycles)`));svg.append(rect);if(right-left>70)svg.append(el('text',{x:left+6,y:y+27,'font-size':12,fill:waits.has(e.name)?'#405164':'white','pointer-events':'none'},e.name));}}
 for(let t=Math.ceil(start/31.25)*31.25;t<=start+window;t+=31.25){svg.append(el('line',{x1:x(t),x2:x(t),y1:26,y2:164,stroke:'#8c9baa','stroke-dasharray':'3 4','stroke-width':1}));svg.append(el('text',{x:x(t),y:190,'text-anchor':'middle','font-size':12,fill:'#536779'},t.toFixed(2)));}
 }
 range.addEventListener('input',draw);zoom.addEventListener('change',draw);draw();
}
</script>'''
Path(stem + '.html').write_text(page.replace('__DATA__', json.dumps(traces)))
print(f'Timeline written to {stem}.html')

# Export an overview alongside the interactive page without plotting dependencies.
colors = {'Preparation':'#517fb7','Effects':'#9b62b5','Voices':'#168a7f','Mix':'#cb8a27','Report':'#477092','Idle':'#e3e8ef','Join wait':'#aeb9c7','Pacing wait':'#f0f2f5'}
parts = ['<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="520" viewBox="0 0 1200 520"><rect width="1200" height="520" fill="white"/><g font-family="sans-serif" fill="#183044">', '<text x="30" y="35" font-size="24">PCM core utilization · first 250 µs</text>']
for i, trace in enumerate(traces):
    y = 100 + i * 180
    parts.append(f'<text x="30" y="{y-18}" font-size="19">{trace["slots"]} tones</text>')
    for core in range(2):
        top = y + core*50
        parts.append(f'<text x="30" y="{top+25}" font-size="15">Core {core}</text>')
        for event in trace['traceEvents']:
            if event.get('ph') != 'X' or event['tid'] != core or event['ts'] >= 250:
                continue
            left = 120 + event['ts']*4
            width = (min(250,event['ts']+event['dur'])-event['ts'])*4
            parts.append(f'<rect x="{left}" y="{top}" width="{max(.2,width)}" height="35" fill="{colors[event["name"]]}"/>')
    for tick in range(9):
        x = 120 + tick*125
        parts.append(f'<path d="M{x} {y-5}v95" stroke="#8593a3" stroke-dasharray="3 4"/><text x="{x}" y="{y+115}" font-size="12" text-anchor="middle">{tick*31.25:g}</text>')
parts.append('<text x="1150" y="395" font-size="13">µs</text>')
for i, (name, color) in enumerate(colors.items()):
    x = 30 + (i % 4)*290
    y = 445 + (i//4)*30
    parts.append(f'<rect x="{x}" y="{y-12}" width="14" height="14" fill="{color}"/><text x="{x+22}" y="{y}" font-size="14">{name}</text>')
parts.append('<text x="30" y="510" font-size="12" fill="#536779">Instrumented render workload with simulated pacing. SPI and PIO submission excluded. Lines mark 31.25 µs deadlines.</text></g></svg>')
Path(stem + '.svg').write_text(''.join(parts))
