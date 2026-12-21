const canvas = document.querySelector('#light');
const ctx = canvas.getContext('2d');
const colors = {Aurora:['#51dbba','#9171ec','#ee85ba'],Original:['#8b98f0','#dd8ab2','#e8ba7f'],Plasma:['#f05f41','#efa242','#973c6a'],Poolside:['#529fcc','#99d8e8','#69d8ca'],Freedom:['#0057b7','#167dd9','#ffd700']};
let palette='Aurora', time=0, previous=0, raf=0, width=600, height=540;
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
let paused = reduced.matches;
// A browser sketch of Luma's renderer: short tapered lines on a grid follow a
// swirling, divergence-free flow built from layered simplex noise. As in the
// real screensaver, each line chases the flow on a spring and takes its color
// from its direction around the palette ring, so swirls show every color.
const ramps = Object.fromEntries(Object.entries(colors).map(([name, stops]) => [name,
 stops.map(hex => [1,3,5].map(offset => parseInt(hex.slice(offset,offset+2),16)))
]));
function tint(position) {
 const ramp = ramps[palette];
 const value = ((position % 1) + 1) % 1 * ramp.length;
 const index = Math.floor(value), blend = value-index;
 return ramp[index].map((channel,i) => Math.round(channel*(1-blend)+ramp[(index+1)%ramp.length][i]*blend));
}
// 3D simplex noise after Stefan Gustavson's public-domain reference.
const perm=new Uint8Array(512),grad3=[1,1,0,-1,1,0,1,-1,0,-1,-1,0,1,0,1,-1,0,1,1,0,-1,-1,0,-1,0,1,1,0,-1,1,0,1,-1,0,-1,-1];
{const p=[...Array(256).keys()];let seed=2463534242;for(let i=255;i>0;i--){seed^=seed<<13;seed^=seed>>>17;seed^=seed<<5;seed>>>=0;const j=seed%(i+1);[p[i],p[j]]=[p[j],p[i]];}for(let i=0;i<512;i++)perm[i]=p[i&255];}
function corner(x,y,z,g){let t=.6-x*x-y*y-z*z;if(t<0)return 0;t*=t;g=g%12*3;return t*t*(grad3[g]*x+grad3[g+1]*y+grad3[g+2]*z);}
function noise3(x,y,z){
 const s=(x+y+z)/3,i=Math.floor(x+s),j=Math.floor(y+s),k=Math.floor(z+s),t=(i+j+k)/6;
 const x0=x-i+t,y0=y-j+t,z0=z-k+t;let i1,j1,k1,i2,j2,k2;
 if(x0>=y0){if(y0>=z0){i1=1;j1=0;k1=0;i2=1;j2=1;k2=0;}else if(x0>=z0){i1=1;j1=0;k1=0;i2=1;j2=0;k2=1;}else{i1=0;j1=0;k1=1;i2=1;j2=0;k2=1;}}
 else if(y0<z0){i1=0;j1=0;k1=1;i2=0;j2=1;k2=1;}else if(x0<z0){i1=0;j1=1;k1=0;i2=0;j2=1;k2=1;}else{i1=0;j1=1;k1=0;i2=1;j2=1;k2=0;}
 const ii=i&255,jj=j&255,kk=k&255;
 return 32*(corner(x0,y0,z0,perm[ii+perm[jj+perm[kk]]])
  +corner(x0-i1+1/6,y0-j1+1/6,z0-k1+1/6,perm[ii+i1+perm[jj+j1+perm[kk+k1]]])
  +corner(x0-i2+1/3,y0-j2+1/3,z0-k2+1/3,perm[ii+i2+perm[jj+j2+perm[kk+k2]]])
  +corner(x0-.5,y0-.5,z0-.5,perm[ii+1+perm[jj+1+perm[kk+1]]]));
}
// [features across the screen, weight, noise time per second]
const LAYERS=[[1.1,1,.14],[3.2,.3,.45]];
const FLOW_GAIN=.065;
function potential(x,y,t){let value=0;for(const [scale,weight,rate] of LAYERS)value+=weight*noise3(x*scale,y*scale,t*rate+scale*3.1);return value;}
let columns=0,rows=0,spacing=10,lines=null;
function flowAt(index,t,out){
 const column=index%columns,row=(index-column)/columns;
 // The pattern also travels, the way the fluid carries its eddies along.
 const x=(column+.5*(row%2))*spacing/width*(width/Math.min(width,height))-t*.035;
 const y=row*spacing/height*(height/Math.min(width,height))+t*.012;
 const e=.004;
 out[0]=FLOW_GAIN*(potential(x,y+e,t)-potential(x,y-e,t))/(2*e);
 out[1]=-FLOW_GAIN*(potential(x+e,y,t)-potential(x-e,y,t))/(2*e);
}
// Per line: endpoint x/y, endpoint velocity x/y, spring stiffness, damping.
function layout(){
 spacing=Math.max(10,Math.min(width,height)/43);
 const nextColumns=Math.ceil(width/spacing)+3,nextRows=Math.ceil(height/spacing)+3;
 if(nextColumns===columns&&nextRows===rows&&lines)return;
 columns=nextColumns;rows=nextRows;lines=new Float32Array(columns*rows*6);
 const target=[0,0];
 for(let index=0;index<columns*rows;index++){
  flowAt(index,time,target);
  // Like Luma's line variance: some lines snap to the flow, others lag and sway.
  const variance=.5+.5*noise3(index*.37,index*.11,9.7);
  lines.set([target[0],target[1],0,0,3+22*(1-variance),3+2*variance],index*6);
 }
}
function step(dt){
 const target=[0,0];
 for(let index=0,o=0;index<columns*rows;index++,o+=6){
  flowAt(index,time,target);
  lines[o+2]=(1-dt*lines[o+5])*lines[o+2]+(target[0]-lines[o])*lines[o+4]*dt;
  lines[o+3]=(1-dt*lines[o+5])*lines[o+3]+(target[1]-lines[o+1])*lines[o+4]*dt;
  lines[o]+=dt*lines[o+2];lines[o+1]+=dt*lines[o+3];
 }
}
function render(){
 if(!lines)layout();
 ctx.globalAlpha=1;
 ctx.fillStyle='#020305';ctx.fillRect(0,0,width,height);
 ctx.lineCap='round';
 for(let index=0,o=0;index<columns*rows;index++,o+=6){
  const column=index%columns,row=(index-column)/columns;
  const x=(column-1+.5*(row%2))*spacing,y=(row-1)*spacing;
  const ex=lines[o],ey=lines[o+1],magnitude=Math.hypot(ex,ey);
  const strength=Math.min(1,2.5*magnitude);
  if(strength<.03)continue;
  const length=spacing*Math.min(3,.5+5*magnitude);
  const dx=ex/magnitude*length,dy=ey/magnitude*length;
  const rgb=tint(Math.atan2(ey,ex)/(2*Math.PI)+.5);
  const gradient=ctx.createLinearGradient(x-dx*.5,y-dy*.5,x+dx*.5,y+dy*.5);
  gradient.addColorStop(0,`rgba(${rgb},0)`);
  gradient.addColorStop(.7,`rgba(${rgb},${strength*.95})`);
  gradient.addColorStop(1,`rgba(${rgb.map(c=>Math.round(c+(255-c)*.38))},${strength})`);
  ctx.strokeStyle=gradient;
  ctx.lineWidth=spacing*(.08+.2*strength*strength*(3-2*strength));
  ctx.beginPath();ctx.moveTo(x-dx*.5,y-dy*.5);
  ctx.quadraticCurveTo(x-dy*.055,y+dx*.055,x+dx*.5,y+dy*.5);ctx.stroke();
 }
}
function resize(){const rect=canvas.getBoundingClientRect();width=rect.width;height=rect.height;const dpr=Math.min(devicePixelRatio||1,2);canvas.width=Math.round(width*dpr);canvas.height=Math.round(height*dpr);ctx.setTransform(dpr,0,0,dpr,0,0);layout();render();}
function tick(timestamp){raf=0;if(paused||document.hidden)return;const dt=Math.min((timestamp-previous)/1000,.05);time+=dt;previous=timestamp;step(dt);render();raf=requestAnimationFrame(tick);}
function animate(){cancelAnimationFrame(raf);raf=0;previous=performance.now();if(!paused&&!document.hidden)raf=requestAnimationFrame(tick);}
const motion=document.querySelector('#motion');function updateMotion(){motion.textContent=paused?'Play animation':'Pause animation';motion.setAttribute('aria-pressed',String(paused));animate();}
motion.addEventListener('click',()=>{paused=!paused;updateMotion();});
reduced.addEventListener('change',()=>{paused=reduced.matches;updateMotion();});
document.addEventListener('visibilitychange',animate);
document.querySelectorAll('[data-palette]').forEach(button=>button.addEventListener('click',()=>{palette=button.dataset.palette;document.querySelectorAll('[data-palette]').forEach(b=>{const selected=b===button;b.classList.toggle('selected',selected);b.setAttribute('aria-pressed',String(selected));});document.querySelector('#palette-name').textContent=`${String(Object.keys(colors).indexOf(palette)+1).padStart(2,'0')} / ${palette.toUpperCase()}`;showSaver();render();}));
const clock=document.querySelector('#clock'),taskbarTime=document.querySelector('#taskbar-time');function updateClock(){const now=new Intl.DateTimeFormat(undefined,{hour:'2-digit',minute:'2-digit',hourCycle:'h23'}).format(new Date());clock.textContent=now;taskbarTime.textContent=now;}
document.querySelector('#clock-toggle').addEventListener('change',event=>{clock.hidden=!event.target.checked;updateClock();showSaver();});
// The preview tells the screensaver story: an idle Windows desktop, a short
// countdown, then Luma. Pointer movement (or a tap) wakes it like the real one.
const screenEl=document.querySelector('#screen'),desktop=document.querySelector('#desktop'),chip=document.querySelector('#idle-chip'),idleCount=document.querySelector('#idle-count');
let idleTimer=0,countdown=0;
function stopTimers(){clearTimeout(idleTimer);clearInterval(countdown);}
function showSaver(){stopTimers();desktop.classList.add('hidden');}
function startIdle(){stopTimers();let left=3;idleCount.textContent=left;chip.classList.remove('quiet');countdown=setInterval(()=>{left-=1;if(left<=0)showSaver();else idleCount.textContent=left;},1000);}
function wake(){stopTimers();desktop.classList.remove('hidden');chip.classList.add('quiet');idleTimer=setTimeout(startIdle,1200);}
screenEl.addEventListener('pointermove',event=>{if(event.pointerType!=='touch')wake();});
screenEl.addEventListener('click',wake);
if(matchMedia('(hover: none)').matches)document.querySelector('#wake-hint').textContent='Tap the screen to wake it';
if(reduced.matches)showSaver();
else new IntersectionObserver((entries,observer)=>{if(entries.some(entry=>entry.isIntersecting)){observer.disconnect();if(!desktop.classList.contains('hidden'))startIdle();}},{threshold:.6}).observe(screenEl);
updateClock();setInterval(updateClock,1000);new ResizeObserver(resize).observe(canvas);resize();updateMotion();
