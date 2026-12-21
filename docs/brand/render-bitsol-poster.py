from reportlab.pdfgen import canvas
from reportlab.lib.colors import HexColor
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from pathlib import Path
import sys
for n,f in [('mono','DejaVuSansMono.ttf'),('bold','DejaVuSansMono-Bold.ttf')]:pdfmetrics.registerFont(TTFont(n,'/usr/share/fonts/truetype/dejavu/'+f))
W,H=1200,790
c=canvas.Canvas(sys.argv[1],pagesize=(W,H))
c.setTitle('bitSOL VM for PQai | Post-quantum policy lint')
bg='#050607'; panel='#0B0F0E'; rule='#2A3330'; fg='#EAF4EF'; mute='#A4B3AA'; signal='#00E5FF'; mint='#14F195'; gold='#FFC857'; orange='#F7931A'; violet='#9945FF'
def t(x,y,s,sz=13,col=fg,font='mono'):
 c.setFont(font,sz);c.setFillColor(HexColor(col));c.drawString(x,H-y,s)
def box(x,y,w,h):
 c.setFillColor(HexColor(panel));c.setStrokeColor(HexColor(rule));c.roundRect(x,H-y-h,w,h,12,fill=1,stroke=1)
def line(x,y,a,b,col=rule):
 c.setStrokeColor(HexColor(col));c.line(x,H-y,a,H-b)
def claw(x,y):
 c.saveState();c.translate(x,H-y);c.scale(.6,.6)
 for sign,col in [(-1,orange),(1,mint)]:
  p=c.beginPath();p.moveTo(sign*8,-55);p.curveTo(sign*58,-37,sign*72,0,sign*44,42);p.curveTo(sign*50,11,sign*31,-2,sign*14,10);p.curveTo(sign*6,-1,sign*3,-20,sign*8,-55);p.close()
  c.setFillColor(HexColor(col));c.drawPath(p,fill=1,stroke=0)
 c.setStrokeColor(HexColor(violet));c.setLineWidth(4);c.line(0,-51,0,-65);c.restoreState()
c.setFillColor(HexColor(bg));c.rect(0,0,W,H,stroke=0,fill=1)
t(42,51,'bS_',28,signal,'bold');t(113,50,'bitSOL VM  /  PQai',17,fg,'bold');claw(1118,94)
# Archived: the v1 sample slots are in the past on Solana mainnet. See bitsol-vm-v2.
c.setStrokeColor(HexColor(gold));c.setLineWidth(1.5);c.roundRect(560,H-66,480,36,8,fill=0,stroke=1)
t(576,47,'ARCHIVED v1 SAMPLE',13,gold,'bold');t(576,61,'slots now past on mainnet · current: bitsol-vm-v2',11,mute)
t(42,110,'One policy. One 32-byte commitment.',39,fg,'bold')
t(44,147,'Model and lint post-quantum migration policies before anyone enforces them.',16,mute)
line(42,169,1158,169)
for x,tag,title,body in [
(42,'01 / INPUT','Write the policy',['Hybrid authorization first.','PQ-only after a chosen boundary.','Add an independent recovery path.']),
(420,'02 / ENCODE','Canonical bytes',['BSVM · v1 · expression','52 bytes in the example below.','Depth ≤ 16 · nodes ≤ 64.']),
(798,'03 / COMMIT','SHA-256',['Domain: bitsol-vm/policy/v1','32-byte digest of the policy encoding.','A commitment is not enforcement.'])]:
 box(x,191,360,144);t(x+17,216,tag,12,signal,'bold');t(x+17,248,title,22,fg,'bold')
 for i,s in enumerate(body):t(x+17,273+i*19,s,13,mute)
t(43,363,'EXAMPLE COMMITMENT',11,signal,'bold')
t(245,363,'1f8bd56c815c66060bdffdd9d79c9f0c79f536e78d7ebe3eea3897444e290940',14)
box(42,388,542,228);box(605,388,553,228)
t(60,420,'Solana clock · illustrative slots',20,fg,'bold')
for y,a,b,col in [(453,'Before 400,000,000','Ed25519 + FN-DSA-512 required',orange),(499,'From 400,000,000','FN-DSA-512 alone is allowed',mint),(545,'From 420,000,000','SLH-DSA recovery is also allowed',violet)]:
 t(61,y,a,14,col,'bold');t(61,y+19,b,13,mute)
t(61,598,'PQ keys alone cannot authorize in the first phase.',12,mute)
t(623,420,'Lint verdicts',20,fg,'bold')
for y,a,b,col in [(460,'OPEN','Classical-only authorization never ends.', '#FF6B6B'),(505,'CLOSES','It ends at a specified height.',gold),(550,'CLOSED','Classical keys alone never authorize.',signal)]:
 t(624,y,a,15,col,'bold');t(737,y,b,12)
t(624,598,'Verdicts describe policy logic, not chain state.',12,mute)
t(43,653,'CHAIN CLOCKS',12,signal,'bold')
t(186,653,'Bitcoin  /  Solana  /  Zcash  /  Ethereum  /  Tempo  /  Midnight',15)
line(42,675,1158,675)
t(43,702,'Reference interpreter: verifies no signatures, binds no messages, runs on no chain.',13,mute)
t(43,724,'Unaudited research. No network affiliation or endorsement.',12,mute)
t(43,760,'$ python3 src/bitsol_vm.py demo',17,signal,'bold')
c.save()
