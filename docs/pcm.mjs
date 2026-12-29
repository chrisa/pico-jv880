// Run node docs/pcm.mjs from the repository root. No dependencies.
import { writeFileSync } from 'node:fs'

const ink='#162e45', muted='#475f74', teal='#00796f', blue='#315fb4', gold='#a85812'
const svg = [`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1320 1380" width="1320" height="1380" role="img" aria-labelledby="title desc">
<title id="title">JV-880 PCM data flow at 28 tones</title>
<desc id="desc">Four signed 8-bit deltas and a 4-bit scale update a signed 20-bit reference and feed a separate interpolation path. Core zero processes effects and thirteen tones while core one processes fifteen tones. Core zero mixes the results in slot order. The previous accumulation supplies this step's stereo output.</desc>
<defs><marker id="tip" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse"><path fill="${muted}" d="M0 0L10 5L0 10Z"/></marker></defs>
<rect width="1320" height="1380" fill="#f6f8fb"/>
<g font-family="Lato,Arial,sans-serif" fill="${ink}">`]
function text(x,y,s,size=18,color=ink,weight=400,anchor='start'){
  svg.push(`<text x="${x}" y="${y}" font-size="${size}" fill="${color}" font-weight="${weight}" text-anchor="${anchor}">${s}</text>`)
}
function rect(x,y,w,h,color,r=6){
  svg.push(`<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="${color}"/>`)
}
function arrow(d,both=false){
  svg.push(`<path d="${d}" fill="none" stroke="${muted}" stroke-width="2" marker-end="url(#tip)" ${both?'marker-start="url(#tip)"':''}/>`)
}
function box(x,y,w,title,detail,c=blue){
  rect(x,y,w,72,c===blue?'#e2ebfc':c===teal?'#d7f2ee':'#fbead6')
  text(x+w/2,y+29,title,20,c,700,'middle')
  text(x+w/2,y+54,detail,17,ink,400,'middle')
}
function section(y,s){text(40,y,s,16,muted,700)}
text(40,54,'JV-880   /   One PCM step',38,ink,700)
text(40,88,'28-tone target   ·   Default cap 12   ·   400 MHz per core',20,muted)
text(1280,54,'31.25 µs',35,ink,700,'end')
text(1280,88,'12,500 cycles per core   /   625 emulated cycles',19,muted,400,'end')
section(140,'01    REGISTER TRAFFIC    /    ASYNCHRONOUS')
box(40,158,220,'H8 controller','Up to 7 × 8-bit writes',teal)
box(310,158,260,'SPI0 + DMA 0 / 1','16 × u16 in · 3 × u16 back',teal)
box(620,158,280,'Core 0 polls DMA','128 events · CPU reply')
box(950,158,330,'Chip registers','RAM1 · 20 bits / RAM2 · 16 bits')
for(const x of [260,570,900]) arrow('M'+x+' 194h50',true)
arrow('M1115 230v68')
section(280,'02    PIO TX BELOW 5 FRAMES    /    CORE 0')
box(40,298,310,'Previous stereo mix','s20 → 2 × s16 per channel',gold)
box(380,298,310,'Effects overlap core 1','16-bit RAM · 14 data + 2 shift',gold)
box(720,298,560,'Select rows and snapshot pitch','32 × u16 pitch steps · core 0 gets fewer tones')
arrow('M1000 370v67')
section(416,'03    ONE TONE    /    FROM FLASH TO A SIGNED 20-BIT SAMPLE')
box(40,437,330,'Flash → SRAM on a miss','16 bytes per block · 4 × 32-bit loads',teal)
box(420,437,350,'Per-tone SRAM window','2 × 16 B deltas + 16 B scales',teal)
box(820,437,460,'Wave address and phase','4 bank bits + 20 offset bits · 14 phase bits')
arrow('M370 473h50')
arrow('M820 473H770')
arrow('M595 509v19H205v21')
rect(40,549,330,156,'#ffffff',10)
text(60,578,'Four or five bytes per step',20,ink,700)
for(let i=0;i<5;i++){
  const x=60+i*59
  rect(x,593,54,39,i===0?gold:teal)
  text(x+27,619,i===0?'u8':'Δ'+i,18,'white',700,'middle')
}
text(60,661,'Optional scale byte → one u4',17,gold,700)
text(60,686,'Four signed changes · 4 × s8',17,teal,700)
arrow('M370 627h50')
rect(420,549,350,156,'#e2ebfc',10)
text(440,579,'Shared starting point',20,blue,700)
text(440,609,'Start both paths at the old s20 value',18)
text(440,638,'Right shift = (10 − scale) mod 16',17)
text(440,666,'Round each contribution and clip',17)
text(440,688,'each sum to −524,288 … +524,287',17)
arrow('M770 627h25v-42h25')
arrow('M795 627v42h25')
box(820,549,460,'Next reference · s20','Add 0–4 scaled deltas → save for next step',gold)
box(820,633,460,'Current sample · s20','3 × SMULW · 7-bit phase index · clip each sum')
text(40,739,'Example   /   Δ = +12, scale = 3   →   (12 × 1024) ÷ 128 = +96   →   next reference = 1,000 + 96 = 1,096',18,ink,700)
svg.push('<g transform="translate(0 340)">')
text(40,435,'04    PARALLEL VOICE TRANSFORMS    /    ONE MATRIX ROW PER TONE',16,muted,700)
text(1280,435,'s = signed   ·   u = unsigned   ·   B = bytes',17,muted,400,'end')
rect(40,454,1240,342,'#ffffff',12)
const columns=[
  [154,5,'Wave data','u4 + 4 × s8',teal],
  [377,3,'Interpolate','u12 × s8 → s20',blue],
  [591,2,'Filter','2 × s20 state',blue],
  [805,3,'Envelopes','3 × u15 level',blue],
  [1016,2,'Gain','s20 × s8 → clip',blue],
  [1214,4,'Route','s8 → s16 factors',gold]
]
columns.forEach(([x,n,label,detail,color],index)=>{
  text(x,487,label,20,color,700,'middle')
  text(x,512,detail,17,muted,400,'middle')
  for(const y of [534,662]){
    const w=112/n
    for(let i=0;i<(y===534?13:15);i++) for(let j=0;j<n;j++){
      rect(x-56+j*w,y+7*i,w-2,5,index===0&&j===0?gold:color,1)
    }
    if(index+1<columns.length) arrow('M'+(x+65)+' '+(y+48)+'H'+(columns[index+1][0]-66))
  }
})
for(const [i,y] of [583,711].entries()){
  svg.push(`<g transform="translate(72 ${y}) rotate(-90)">`)
  text(0,0,'Core '+i+' × '+(i===0?13:15),16,ink,700,'middle')
  svg.push('</g>')
}
text(154,784,'4 MiB ROM',16,teal,700,'middle')
text(680,784,'s20 after interpolation   ·   32-bit filter arithmetic   ·   2 gain envelopes + 1 filter envelope',17,muted,400,'middle')
text(1214,784,'s28 then >> 5',16,gold,700,'middle')
arrow('M1214 796v54')
section(833,'05    JOIN AND OUTPUT    /    CORE 0')
box(900,850,380,'Mix 28 slots in order','Round → s20 clip per add · first IRQ',gold)
arrow('M900 886H830')
box(490,850,340,'State for next step','s20 stereo mix + s20 sends',gold)
text(40,877,'112–140 logical ROM bytes per step',21,ink,700)
text(40,905,'Core 0 also processes effects',18,muted)
box(40,946,260,'Held DAC pair','2 × stereo s16',gold)
box(350,946,260,'Rounded mean','s32 sum → s16 per channel')
box(660,946,260,'CPU FIFO push','1 × u32 packed stereo')
box(970,946,310,'PIO0 SM0 → I²S','32 kHz · 16 bits per channel',teal)
for(const x of [300,610,920]) arrow('M'+x+' 982h50')
svg.push('</g></g></svg>')
writeFileSync(new URL('pcm.svg',import.meta.url),svg.join('\n')+'\n')
