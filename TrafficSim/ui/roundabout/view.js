import {drawCar, drawWalker} from '../crossroads/overhead.js';
import {paintGround, landscape, trace, disc} from './surface.js';
import {placeSignals, signal} from './signals.js';
export {drawPerspective} from './cameras.js';

const unit=2.5;
const limit=(n,lo,hi)=>Math.min(hi,Math.max(lo,n));
let view;

function size(canvas) {
  return Math.min(canvas.clientWidth/690,canvas.clientHeight/616);
}
function redraw() {
  if(view) drawOverhead(view.canvas,view.frame);
}
export function resetView() {
  if (view) {
    view.x=345; view.y=703; view.zoom=1;
    redraw();
  }
}
export function zoomBy(factor,offsetX=0,offsetY=0) {
  if(!view) return;
  const zoom=limit(view.zoom*factor,1,7);
  if(zoom<=1) return resetView();
  const adjust=(1/view.zoom-1/zoom)/size(view.canvas);
  view.x+=offsetX*adjust; view.y+=offsetY*adjust;
  view.zoom=zoom;
  redraw();
}

function attach(canvas,frame) {
  const events=new AbortController();
  const target={canvas,frame,x:345,y:703,zoom:1,events,models:new Map(),
    scene:document.createElement('canvas'),poles:placeSignals(frame.map),trees:landscape(frame.map)};
  const listen=(event,fn)=>canvas.addEventListener(event,fn,{signal:events.signal,passive:false});
  canvas.style.touchAction='none';
  listen('wheel',e=>{
    e.preventDefault();
    zoomBy(e.deltaY<0 ? 1.28 : 1/1.28,e.offsetX-canvas.clientWidth/2,e.offsetY-canvas.clientHeight/2);
  });
  listen('dblclick',resetView);
  listen('pointerdown',e=>{
    if(e.button!==0) return;
    target.dragged=false;
    if(target.zoom<=1) return;
    target.pointer={x:e.clientX,y:e.clientY,u:target.x,v:target.y,id:e.pointerId};
    canvas.setPointerCapture(e.pointerId);
  });
  listen('pointermove',e=>{
    const p=target.pointer;
    if(!p || p.id!==e.pointerId) return;
    const dx=e.clientX-p.x,dy=e.clientY-p.y;
    if(!target.dragged && Math.hypot(dx,dy)<3) return;
    target.dragged=true;
    const k=size(canvas)*target.zoom;
    target.x=p.u-dx/k;target.y=p.v-dy/k;
    redraw();
  });
  listen('lostpointercapture',()=>{target.pointer=null;canvas.style.cursor=target.zoom>1?'grab':'';});
  return target;
}

export function releaseView() {
  if(view) {
    view.events.abort();
    view.canvas.style.cursor='';
    view.canvas.style.touchAction='';
    view=undefined;
  }
}

export function hitTest(canvas,event,frame) {
  if(!view || view.dragged || !canvas.clientWidth) return null;
  const scale=size(canvas)*view.zoom;
  const x=(event.offsetX-canvas.clientWidth/2)/scale+view.x;
  const y=(event.offsetY-canvas.clientHeight/2)/scale+view.y;
  let nearest=null, distance=Infinity;
  for(const c of frame.cars) {
    const dx=x-c.x,dy=y-c.y;
    const across=Math.abs(dx*Math.sin(c.angle)-dy*Math.cos(c.angle));
    const along=Math.abs(dx*Math.cos(c.angle)+dy*Math.sin(c.angle));
    if(across<4.4 && along<7 && distance>dx*dx+dy*dy) {
      nearest=c; distance=dx*dx+dy*dy;
    }
  }
  return nearest;
}

function ribbon(g,points) {
  g.save();
  g.lineCap=g.lineJoin='round';
  trace(g,points,5.4,'#124649bd');
  trace(g,points,3.6,'#39ebba');
  g.setLineDash([4,10]);
  trace(g,points,1.45,'#ebfffa');
  g.restore();
}

function selected(g,c,k,halfW,halfH) {
  const x=limit(c.x,view.x-halfW+12/k,view.x+halfW-12/k);
  const y=limit(c.y,view.y-halfH+12/k,view.y+halfH-12/k);
  g.save();
  g.translate(x,y);
  if(c.x===x && c.y===y) {
    g.rotate(c.angle);
    g.lineJoin='round';
    const outline=[[-7,-4],[7,-4],[7,4],[-7,4],[-7,-4]];
    trace(g,outline,3.2,'#073d39');
    trace(g,outline,1.6,'#56ffcb');
  } else {
    g.scale(1/k,1/k);
    g.rotate(Math.atan2(c.y-y,c.x-x));
    disc(g,0,0,10,'#104846');
    trace(g,[[-2,-5],[3,0],[-2,5]],2.5,'#56ffcb');
  }
  g.restore();
}

export function drawOverhead(canvas,frame) {
  if(!frame.map || !canvas.clientWidth || !canvas.clientHeight) return;
  if(!view || view.canvas!==canvas) view=attach(canvas,frame);
  view.frame=frame;
  const dpr=Math.min(window.devicePixelRatio||1,2);
  const w=Math.round(canvas.clientWidth*dpr),h=Math.round(canvas.clientHeight*dpr);
  const k=size(canvas)*view.zoom,d=k*dpr;
  const hw=w/(2*d),hh=h/(2*d);
  view.x=limit(view.x,Math.min(345,hw),Math.max(345,690-hw));
  view.y=limit(view.y,Math.min(703,395+hh),Math.max(703,1011-hh));
  canvas.style.cursor=view.zoom<=1?'':view.pointer?'grabbing':'grab';
  const transform=[d,0,0,d,w/2-view.x*d,h/2-view.y*d];
  const stamp=[w,h,...transform].join('/');
  if(view.stamp!==stamp || canvas.width!==w || canvas.height!==h) {
    view.stamp=stamp;
    const field=view.scene;
    canvas.width=field.width=w;canvas.height=field.height=h;
    const ctx=field.getContext('2d',{alpha:false});
    ctx.setTransform(...transform);
    paintGround(ctx,frame.map,view.trees);
    for(const p of view.poles) trace(ctx,[p.base,[p.x,p.y]],1.05,'#35495a');
    view.scale=d*unit;
    view.models.clear();
  }
  const g=canvas.getContext('2d',{alpha:false});
  g.setTransform(1,0,0,1,0,0);
  g.drawImage(view.scene,0,0);
  g.setTransform(...transform);
  if(frame.path?.length) ribbon(g,frame.path);
  const visible=(c,pad)=>Math.abs(c.x-view.x)<=hw+pad && Math.abs(c.y-view.y)<=hh+pad;
  g.save();
  g.scale(unit,unit);
  for(const c of frame.cars) {
    if(visible(c,8)) drawCar(g,{...c,x:c.x/unit,y:c.y/unit},frame.tick,view);
  }
  g.restore();
  const picked=frame.cars.find(c=>c.id===frame.selectedCarId);
  if(picked) selected(g,picked,k,hw,hh);
  for(const ped of frame.pedestrians) {
    if(!visible(ped,5)) continue;
    const factor=Math.max(unit,4.3/k);
    g.save();g.translate(ped.x,ped.y);g.scale(factor,factor);
    const crossing=frame.map.crossings[ped.approach];
    g.rotate((crossing?.angle??0)+Math.PI/2);
    drawWalker(g,{...ped,x:0,y:0,approach:0},frame.tick);
    g.restore();
  }
  view.poles.forEach((p,i)=>{
    if(visible(p,18)) signal(g,p.x,p.y,limit(1/k,0.52,1.23),frame.lights[i]);
  });
  g.setTransform(1,0,0,1,0,0);
}
