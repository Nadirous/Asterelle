"""Generate the original pixel-art floor plan and characters for Coworking."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
import random

output = Path(__file__).resolve().parents[1] / "src" / "coworking-assets"
output.mkdir(parents=True, exist_ok=True)
plan = Image.new("RGB", (600, 370), "#dfd7ed")
paint = ImageDraw.Draw(plan)
mono = ImageFont.truetype("DejaVuSansMono.ttf", 6)
mono_bold = ImageFont.truetype("DejaVuSansMono-Bold.ttf", 7)
random.seed(26)

def box(x, y, w, h, color):
    paint.rectangle((x, y, x + w - 1, y + h - 1), fill=color)

def tag(x, y, text, color="#aeb4ca"):
    paint.text((x, y), text, font=mono_bold, fill=color)

def tile(x, y, w, h, color, line, step=18):
    box(x, y, w, h, color)
    for i in range(y, y+h, step):
        box(x, i, w, 1, line)
        for j in range(x + (step//2 if i//step%2 else 0), x+w, step):
            box(j, i, 1, min(step,y+h-i), line)

def wood(x, y, w, h, upper="#e1ab79", edge="#815d52"):
    box(x+3,y+3,w,h+1,"#151420")
    box(x,y+3,w,h,edge)
    box(x,y,w,h-3,upper)
    box(x+1,y+1,w-2,1,"#f1c99f")
    box(x+1,y+h-4,w-2,1,"#b07b61")
    for j in range(x+4,x+w-5,8):
        box(j,y+5,4,1,"#ca9167")

def plant(x,y,size=1):
    for dx,dy,w,h,c in [
        (2,11,14,4,"#151723"),(5,9,10,7,"#55474d"),(6,9,8,2,"#a07e6b"),
        (7,4,5,7,"#306456"),(3,3,7,5,"#4f8e71"),(9,1,6,6,"#3d795f"),
        (5,0,4,5,"#79a881"),(9,5,6,3,"#67a081"),
    ]: box(x+dx*size,y+dy*size,w*size,h*size,c)

def seat(x,y,color):
    box(x+2,y+2,14,11,"#171723")
    box(x,y,14,10,"#323447")
    box(x+1,y+1,12,7,color)
    box(x+2,y+8,10,2,"#292d41")

def screen(x,y,color):
    box(x+9,y+8,3,5,"#322a34"); box(x+5,y+12,11,2,"#483b45")
    box(x,y,22,10,"#292637"); box(x+1,y+1,20,7,"#37394d")
    box(x+2,y+2,18,5,color)
    box(x+4,y+3,7,1,"#dee0e4"); box(x+4,y+5,10,1,"#a8b9cf")

def desktop(x,y,accent,index):
    # The character stands or sits in the open space directly in front of this workstation.
    wood(x-32,y-34,64,23)
    box(x-26,y-11,4,8,"#483742"); box(x+22,y-11,4,8,"#483742")
    screen(x-13,y-35,accent)
    box(x-12,y-19,19,3,"#cdc0b6"); box(x-11,y-18,16,1,"#777685")
    box(x+10,y-19,4,3,"#d4c6bc")
    box(x+18,y-25,7,6,"#685369"); box(x+21,y-24,4,3,"#f0aa8d")
    if index%2: box(x-26,y-23,9,6,"#d4b8a0")
    else: box(x-26,y-23,9,6,"#8d9eb9")
    seat(x-7,y+3,"#57566e")
    box(x-7,y+16,14,9,"#55466c")
    paint.text((x-4,y+16),str(index+1).zfill(2),font=mono,fill="#e3d6ea")

# A small workshop seen from above. Seats match the twelve active positions in the app.
box(24,22,561,334,"#c2b5d3")
box(18,16,563,333,"#4a3b54")
box(24,23,551,320,"#826785")
tile(30,53,539,283,"#bc957d","#aa826e",14)
for _ in range(310):
    x=random.randrange(32,565); y=random.randrange(54,334)
    box(x,y,random.choice((1,2,3)),1,random.choice(("#c6a08b","#b58e78","#b68f7b")))
box(30,28,539,26,"#53435f")
box(30,28,539,2,"#867192")
box(26,27,4,313,"#795f7b"); box(568,27,5,313,"#775b75")
box(30,336,539,4,"#77607d")

# Sunlit fanlight and shelf across the rear wall.
for x in [45,120,195,270,345,447]:
    box(x,31,62,18,"#342e48"); box(x+3,33,56,13,"#b9b5dc")
    box(x+5,34,52,1,"#dfd9ec");box(x+31,34,2,11,"#6f668d")
    box(x+4,45,54,1,"#dbbba9")
for x in [50,125,200,275,350]:
    paint.polygon([(x,53),(x+34,53),(x+61,82),(x+21,82)],fill="#d0ac90")
    paint.line([(x+3,55),(x+20,77)],fill="#e3c2a1")
wood(33,63,38,18)
for i,c in enumerate(["#56467a","#8ba299","#f0c992","#9c7095","#d88883"]):
    box(37+i*6,65,4,9,c)
plant(402,63)
box(77,65,135,13,"#e9c9ae")
tag(82,67,"BUREAUX PARTAGÉS","#4c3b53")

# Two rows of desks on woven lavender mats.
for y in [101,208]:
    box(51,y,355,78,"#8d708e"); box(53,y+2,351,74,"#8775a4")
    box(56,y+5,345,68,"#9d8bb7"); box(59,y+8,339,62,"#8c7aa9")
    for x in range(58,400,9):
        box(x,y+3,5,1,"#d1bfd6");box(x,y+75,5,1,"#b3a0c4")
    for x in [101,193,285]:
        box(x+32,y+10,1,57,"#9987b1")
for y in [150,257]:
    for col,x in enumerate([89,181,273,365]):
        desktop(x,y,["#8399c8","#9e7bc9","#75aaa0","#c58582"][col],(0 if y==150 else 4)+col)
for x in range(55,407,12): box(x,189,5,1,"#e0c3a7")
plant(38,282); plant(397,283)

# Glass-front meeting room with a large shared table.
tile(435,53,130,131,"#86a39d","#75968f",15)
box(428,52,6,134,"#69617e")
box(429,56,2,42,"#d1dce4");box(429,102,2,28,"#aac2c6")
box(428,132,5,25,"#a6b0bd");box(428,157,6,29,"#69617e")
box(433,181,133,4,"#68647b")
box(445,76,112,96,"#6c8c89");box(448,79,106,90,"#a3bdb3")
box(442,56,111,14,"#d1e1cf");tag(446,59,"SALLE DE RÉUNION","#335955")
wood(455,101,96,39,"#e6ba9d","#84625b")
box(485,113,26,12,"#6d568c");box(488,115,20,5,"#ccadd7");box(520,115,9,7,"#fff0ce")
for x in [471,518]:
    seat(x,86,"#617d8a");seat(x,141,"#617d8a")
plant(547,153)

# Reading nook and coffee bar, with room in front of the seating for the characters.
tile(435,194,130,140,"#c999a4","#ad7f93",16)
box(428,192,6,43,"#785b7e");box(428,261,6,75,"#785b7e")
box(429,197,2,34,"#c998ad");box(429,266,2,67,"#c998ad")
box(444,200,99,14,"#edd1db");tag(448,203,"COIN PAUSE","#703a63")
box(444,221,111,94,"#a26e94");box(447,224,105,88,"#ba8ab0")
for x in range(450,548,8): box(x,308,4,1,"#e2afca")
box(452,235,70,26,"#8c547b");box(452,231,70,13,"#9f68a0")
box(457,236,60,22,"#ba79aa");box(457,237,27,11,"#d49cbd");box(489,237,27,11,"#c88fb8")
box(452,240,6,17,"#a671a1");box(516,240,6,17,"#a671a1")
wood(517,273,34,22,"#e5b492")
box(528,278,6,6,"#fff0d4");box(534,279,2,3,"#fff0d4")
wood(541,224,21,21,"#bc8cb0")
box(544,226,14,9,"#5d435e");box(548,228,6,3,"#efd2e7")
plant(443,313);plant(549,312)

# Reception mat and entrance.
box(180,330,73,11,"#635377");box(185,332,63,7,"#ac94be")
for x in range(190,243,8): box(x,334,4,1,"#dbbfda")
wood(65,305,81,18,"#c89bad")
box(72,305,15,4,"#e8c2c1");screen(117,300,"#9c7bc8")
tag(88,324,"ACCUEIL","#503c52")
for x,y in [(406,321),(63,182),(396,180),(66,288)]:
    paint.line((x,y,x+8,y),fill="#edcbb2",width=1)
    paint.line((x+4,y-4,x+4,y+4),fill="#ecc3ad",width=1)

plan.resize((1200,740),Image.Resampling.NEAREST).save(output/"plan.png",optimize=True)

# Transparent 28 × 32 sprites, with two frames per palette.
styles=[
    ("#f0c4a4","#604057","#f1a886","#a66365"),("#c89273","#342d4a","#8db4ff","#5476b3"),
    ("#e0ad95","#ab6558","#b09af1","#695c9e"),("#a97158","#2b2536","#8cd7b5","#528b7b"),
    ("#e9b799","#5b465d","#e5bd7f","#a78356"),("#d49779","#4d425c","#ed9bb7","#a65c82"),
    ("#ad795e","#322f45","#89c9e4","#518da9"),("#efc6a9","#88605b","#b1cf9b","#6b9a7a"),
]
sheet=Image.new("RGBA",(28*2,32*len(styles)))
for row,(skin,hair,jacket,shade) in enumerate(styles):
    for frame in range(2):
        avatar=Image.new("RGBA",(28,32))
        pen=ImageDraw.Draw(avatar)
        def p(x,y,w,h,color): pen.rectangle((x,y,x+w-1,y+h-1),fill=color)
        dy=frame
        p(8,3+dy,12,2,"#201b2b"); p(6,5+dy,16,11,"#292035")
        p(7,5+dy,14,9,hair); p(8,6+dy,11,2,"#7f6576")
        p(8,9+dy,12,7,skin); p(7,11+dy,2,3,skin); p(19,11+dy,2,3,skin)
        p(8,9+dy,3,2,hair); p(10,12+dy,2,2,"#2b2233"); p(16,12+dy,2,2,"#2b2233")
        p(13,14+dy,2,1,"#a5716b")
        p(7,16+dy,14,9,"#241f36"); p(8,17+dy,12,7,jacket)
        p(8,22+dy,12,3,shade); p(12,17+dy,4,4,"#e3d4c6")
        p(5,18+dy,3,6,shade);p(20,18-dy,3,6,shade)
        p(5,23+dy,3,2,skin);p(20,23-dy,3,2,skin)
        p(8,25+dy,5,4,"#55536d");p(15,25-dy,5,4,"#55536d")
        p(7,28+dy,6,2,"#241e33");p(15,28-dy,6,2,"#241e33")
        if row%3==2:
            p(5,6+dy,3,8,jacket);p(20,6+dy,3,8,jacket);p(8,4+dy,12,2,jacket)
        if row%4==1:
            p(9,11+dy,11,1,"#514152");p(10,12+dy,3,1,"#773e54");p(16,12+dy,3,1,"#773e54")
        sheet.paste(avatar,(frame*28,row*32))
sheet.save(output/"sprites.png",optimize=True)
