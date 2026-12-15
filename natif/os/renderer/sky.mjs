// Planétarium 2D original. Un seul rendu par redimensionnement, sans RAF permanent.
// Le ciel est décoratif. Le graphe interactif qui l'accompagne emploie exclusivement les notes du coffre.
const TAU=2*Math.PI
const clamp=t=>Math.max(0,Math.min(1,t))
function generator(seed) {
  return ()=>((seed=Math.imul(seed,1664525)+1013904223>>>0)/4294967296)
}
const rng=generator(27182), table=Float32Array.from({length:256*256},rng)
const curve=t=>t*t*(3-2*t)
const at=(x,y)=>table[(y&255)*256+(x&255)]
function noise(x,y) {
  const i=Math.floor(x), j=Math.floor(y), a=curve(x-i), b=curve(y-j)
  return (at(i,j)*(1-a)+at(i+1,j)*a)*(1-b)+(at(i,j+1)*(1-a)+at(i+1,j+1)*a)*b
}
function fbm(x,y,n=5){
  let sum=0,k=.51
  for(let i=0;i<n;i++){sum+=k*noise(x,y);k*=.51;[x,y]=[x*1.72-y*1.07+21,y*1.72+x*1.07+11]}
  return sum
}
function stops(g,colors){colors.forEach(([n,color])=>g.addColorStop(n,color));return g}
function disk(ctx,x,y,r,fill) {
  ctx.fillStyle=fill;ctx.beginPath();ctx.arc(x,y,r,0,TAU);ctx.fill()
}
function glow(ctx,x,y,w,h,colors){
  ctx.save();ctx.translate(x,y);ctx.scale(w,h)
  disk(ctx,0,0,1,stops(ctx.createRadialGradient(0,0,0,0,0,1),colors))
  ctx.restore()
}

let marble
function planet(){
  if(marble)return marble
  const size=568
  const surface=document.createElement('canvas')
  surface.width=surface.height=size
  const ctx=surface.getContext('2d')
  const im=ctx.createImageData(size,size),data=im.data
  for(let y=0;y<size;y++)for(let x=0;x<size;x++){
    let u=(x+.5)/size*2-1,v=(y+.5)/size*2-1
    const radius=u*u+v*v
    if(radius>1)continue
    const z=Math.sqrt(1-radius), i=(y*size+x)*4
    const lon=Math.atan2(u,z), lat=Math.asin(v)
    const a=lon*1.8-lat*.6, b=lat*3+lon*.55
    const bend=fbm(a+3.1,b*1.4)
    const flow=fbm(a+.7*bend+2.9,b+bend*3)
    const storm=fbm(a*2+flow*2.7,b*5+flow*6+bend*3,6)
    const veins=.5+.5*Math.sin(13*b+flow*14+storm*6)
    const cloud=clamp(.65*storm+.22*flow+.13*veins)
    const light=clamp(.47+.57*(.71*u-.42*v+.52*z)+.27*(cloud-.5))
    const limb=Math.pow(1-z,2.4)
    const gold=Math.pow(light,2.6)
    const glaze=Math.max(0,cloud-.59)*1.6
    const ridges=(cloud-.47)*(.67+.56*light)
    data[i]=65+164*light+75*ridges+74*limb+28*gold
    data[i+1]=15+84*light+94*ridges+83*gold+95*limb+121*glaze
    data[i+2]=48+51*light+69*ridges+34*gold+68*limb+96*glaze
    data[i+3]=255*clamp((1-radius)*size*.3)
  }
  ctx.putImageData(im,0,0)
  const r=size/2
  glow(ctx,r,r,r,r,[[0,'#ffd3b700'],[.7,'#ffd3b700'],[.96,'#ffc39718'],[.995,'#ffdea798'],[1,'#ffdfa770']])
  marble=surface
  return marble
}
function drawRing(ctx,cx,cy,r,half) {
  ctx.save();ctx.translate(cx,cy);ctx.rotate(-.255)
  const colors=['#ffdeae22','#ffd4ae77','#ffddb08a','#ffffddb0','#ffecda46','#ee87584d','#fda27639']
  for(let i=0;i<colors.length;i++){
    const radius=r*(1.85+i*.016)
    ctx.beginPath()
    ctx.ellipse(0,0,radius,radius*.177,0,Math.PI*half,Math.PI*(half+1))
    ctx.strokeStyle=colors[i]
    ctx.lineWidth=i===3?1.25:r*.014
    ctx.stroke()
  }
  ctx.restore()
}
function draw(ctx,w,h,quality){
  const rand=generator(1924)
  const narrow=w/h<1.17
  const px=narrow?w*.78:w*.746,py=h*(narrow?.237:.325)
  const r=Math.min(w*(narrow?.173:.119),h*(narrow?.132:.204))
  const horizon=h*.597
  ctx.fillStyle=stops(ctx.createLinearGradient(0,0,0,h),[
    [0,'#150c19'],[.24,'#2d1021'],[.4,'#57162a'],[.51,'#ab3a4b'],[.597,'#fd916b'],[.725,'#6d1e39'],[1,'#170914']])
  ctx.fillRect(0,0,w,h)
  glow(ctx,px,h*.51,w*.61,h*.57,[[0,'#fdb885e0'],[.33,'#f8856377'],[.64,'#ac3f4537'],[1,'#8e345800']])
  glow(ctx,0,h*.22,w*.66,h*.72,[[0,'#160d1ffe'],[.5,'#210c1cdb'],[1,'#230d2100']])
  glow(ctx,w*.861,horizon,w*.32,h*.27,[[0,'#fff5b9'],[.21,'#ffd698e4'],[.55,'#ff855777'],[1,'#dd556200']])
  for(let i=0;i<Math.floor(w*h/670);i++){
    let x=w*rand(),y=h*.49*rand()
    if(i%3===0)y=.31*h-.15*h*x/w+rand()*rand()*.21*h
    const light=rand()**3
    ctx.fillStyle='rgba(255,235,213,'+(light*.63+.09)+')'
    ctx.fillRect(x,y,.4+light*1.2,.4+light*1.2)
    if(i%133===0){
      const size=rand()*6+2
      glow(ctx,x,y,size*1.55,size*1.55,[[0,'#ffead9aa'],[1,'#ffa48700']])
      glow(ctx,x,y,.9,size,[[0,'#fff9ee'],[1,'#fff9ee00']])
      glow(ctx,x,y,size*.8,.9,[[0,'#fff9ee'],[1,'#fff9ee00']])
    }
  }
  // Diffusion de lumière à l'horizon.
  for(let i=0;i<120;i++){
    const x=rand()*w,y=horizon-h*.2*rand()
    glow(ctx,x,y,w*(.03+.23*rand()),h*(.001+.006*rand()),[[0,'#ffab8721'],[1,'#e74b4d00']])
  }
  glow(ctx,px,py,r*1.62,r*1.62,[[0,'#ff956472'],[.62,'#fe956452'],[.8,'#ff936522'],[1,'#ff805600']])
  drawRing(ctx,px,py,r,1)
  if(quality)ctx.drawImage(planet(),px-r,py-r,r*2,r*2)
  else disk(ctx,px,py,r,stops(ctx.createRadialGradient(px+r*.63,py-r*.6,0,px+r*.63,py-r*.6,r*2),[[0,'#ffe9c2'],[.5,'#ed846c'],[1,'#6e1739']]))
  drawRing(ctx,px,py,r,0)
  glow(ctx,px+r*.9,py-r*.07,r*.44,r*.038,[[0,'#fff8cd'],[1,'#ff9b6100']])
  glow(ctx,px+r*.9,py-r*.07,r*.14,r*.14,[[0,'#ffdfa7e0'],[1,'#ff9b6100']])
  disk(ctx,w*.869,horizon,h*.036,'#ffe4b2')
  const palette=['#d56355','#b73f49','#8b2b42','#651830','#481326','#300d20','#200c1a','#160b16','#0d0a11']
  for(let i=0;i<palette.length;i++){
    const base=horizon+h*(.003*i+.0027*i*i)
    const valley=w*(.83-.024*i)
    const height=h*(.1+.024*i)
    const col=palette[i]
    ctx.beginPath();ctx.moveTo(-2,h)
    for(let x=-2;x<=w+3;x+=quality?1:3){
      const d=(x-valley)/w
      const peak=fbm(6*x/w+i*12,i*1.12,quality?7:4)
      const ridge=height*(peak+.05)*(.05+Math.min(1,Math.abs(d*4.9)))
      const y=base-ridge+h*.011*Math.sin(12*d+i*.71)
      ctx.lineTo(x,y)
    }
    ctx.lineTo(w+5,h);ctx.closePath()
    ctx.fillStyle=stops(ctx.createLinearGradient(0,base-height*.62,0,base+h*.041),
      [[0,col],[.81,col],[1,i<5?['#ffad78','#e5735d','#b04954','#80243c','#571b35'][i]:col]])
    ctx.fill()
    if(i<5){
      ctx.save();ctx.clip()
      glow(ctx,valley,base,w*.18,height*.45,[[0,'#ffc583aa'],[1,'#ff965100']])
      ctx.restore()
    }
  }
  glow(ctx,w*.16,h*.43,w*.71,h*.55,[[0,'#1c0c1abd'],[.5,'#170d1937'],[1,'#260d1a00']])
  ctx.fillStyle=stops(ctx.createLinearGradient(0,h*.58,0,h),[[0,'#13091000'],[1,'#170b17a9']])
  ctx.fillRect(0,h*.58,w,h*.42)
}

export function paintSky(canvas,quiet) {
  const {width:vw,height:vh}=canvas.getBoundingClientRect()
  if(!vw||!vh)return
  const scale=Math.min(quiet?1:1.35,window.devicePixelRatio||1,2250/vw,1350/vh)
  const w=Math.round(vw*scale),h=Math.round(vh*scale)
  if(canvas.dataset.resolution===w+'x'+h+'-'+quiet)return
  canvas.dataset.resolution=w+'x'+h+'-'+quiet
  canvas.width=w;canvas.height=h
  const ctx=canvas.getContext('2d',{alpha:false})
  if(ctx)draw(ctx,w,h,!quiet)
}
