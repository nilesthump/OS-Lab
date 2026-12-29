// Pinhole cameras face along the incoming lanes. Render the ground into a
// local, undistorted texture and resample it in horizontal scanlines. Moving
// cars and people are projected separately at their actual world positions.
import {car,person} from '../crossroads/perspective.js';
import {paintGround,landscape,trace,disc} from './surface.js';
import {placeSignals,signal} from './signals.js';

const cameras=new WeakMap();
const unit=2.5;

function camera(canvas,map,arm,width,height) {
  const entry=map.crossings[arm];
  const co=Math.cos(entry.angle),si=Math.sin(entry.angle);
  const local=(x,y)=>[
    ((y-entry.y)*co-(x-entry.x)*si)/unit,
    ((x-entry.x)*co+(y-entry.y)*si)/unit-6,
  ];
  const tilt=.68,forward=Math.sqrt(1-tilt*tilt);
  const focal=height*1.65;
  const depth=53;
  const project=(x,y,z=0)=>{
    const factor=focal/(depth+forward*y-tilt*z);
    return [width/2+x*factor,height*.49-(tilt*y+forward*z)*factor];
  };
  const inverse=v=>{
    const t=(height*.49-v)/focal;
    const y=t*depth/(tilt-t*forward);
    return [width*(depth+forward*y)/focal,y];
  };
  const [span,far]=inverse(0);
  const near=inverse(height)[1];

  const texture=document.createElement('canvas');
  const ratio=Math.min(1.8*width/span,3000/span,3000/(far-near));
  texture.width=Math.ceil(span*ratio)+2;
  texture.height=Math.ceil((far-near)*ratio)+2;
  const tex=texture.getContext('2d',{alpha:false});
  tex.translate(texture.width/2,far*ratio+1);
  tex.scale(ratio/unit,ratio/unit);
  tex.translate(0,6*unit);
  tex.rotate(-entry.angle-Math.PI/2);
  tex.translate(-entry.x,-entry.y);
  paintGround(tex,map,[]);
  const ground=document.createElement('canvas');
  ground.width=width;
  ground.height=height;
  const g=ground.getContext('2d',{alpha:false});
  for(let row=0;row<height;row++) {
    const [length,y]=inverse(row), extent=length*ratio;
    g.drawImage(texture,(texture.width-extent)/2,1+(far-y)*ratio,extent,(y-inverse(row+1)[1])*ratio,0,row,width,1);
  }
  texture.width=texture.height=0;

  function isVisible(x,y) {
    if(y<near-4 || y>far+5) return false;
    const [u]=project(x,y);
    return u>=-height*.15 && u<=width+height*.15;
  }
  // Trees are static, and draw in order of distance from the lens.
  const trees=landscape(map).map(([x,y,r,k])=>[...local(x,y),r/unit,k]);
  trees.sort((a,b)=>b[1]-a[1]);
  for(const [x,y,r,k] of trees) {
    if (!isVisible(x,y)) continue;
    const [u,v]=project(x,y,r*1.27);
    const s=r*(project(x+1,y)[0]-project(x,y)[0]);
    g.fillStyle='#12403640';
    g.beginPath();
    g.ellipse(...project(x+.7,y-.53),1.08*s,.68*s,0,0,Math.PI*2);
    g.fill();
    trace(g,[project(x,y),project(x,y,2)],.19*s,'#735443');
    disc(g,u,v,s,'#277659');
    disc(g,u,v-.14*s,.92*s,k===0?'#509e69':'#5da87e');
    disc(g,u+.34*s,v-.3*s,.5*s,'#80c37e');
    disc(g,u-.36*s,v-.43*s,.53*s,k===2?'#7fc797':'#9acf81');
    disc(g,u-.32*s,v+.18*s,.41*s,'#78bd78aa');
  }

  // Keep the mast on the same kerb as in the overhead view. Stand the
  // signal a few steps back from the kerb to leave the zebra fully visible.
  const heads=[];
  for(const [index,pole] of placeSignals(map).entries()) {
    const [x,y]=pole.base;
    const [a,b]=local(x,y);
    if(!isVisible(a,b)) continue;
    const [u,v]=local((x+pole.x)/2,(y+pole.y)/2);
    const top=project(u,v,3.8);
    const k=(project(a+1,b)[0]-project(a,b)[0])*.194;
    trace(g,[project(a,b),project(a,b,3.8),top],1.35*k,'#394c5d');
    heads.push({index,top,k});
  }
  const fog=g.createLinearGradient(0,0,0,height*.4);
  fog.addColorStop(0,'#e1f4ff4f');
  fog.addColorStop(1,'#e1f4ff00');
  g.fillStyle=fog;
  g.fillRect(0,0,width,height*.4);
  return {arm,width,height,ground,local,project,isVisible,heads,angle:entry.angle};
}

export function drawPerspective(canvas,frame,arm) {
  const dpr=Math.min(globalThis.devicePixelRatio||1,2);
  const w=Math.round(canvas.clientWidth*dpr),h=Math.round(canvas.clientHeight*dpr);
  if(!w || !h || !frame.map) return;
  let view=cameras.get(canvas);
  if(!view || view.arm!==arm || view.width!==w || view.height!==h || canvas.width!==w || canvas.height!==h) {
    canvas.width=w; canvas.height=h;
    view=camera(canvas,frame.map,arm,w,h);
    cameras.set(canvas,view);
  }
  const g=canvas.getContext('2d');
  g.setTransform(1,0,0,1,0,0);
  g.drawImage(view.ground,0,0);
  const draw=[];
  function collect(data,isCar) {
    const [x,y]=view.local(data.x,data.y);
    if(view.isVisible(x,y)) draw.push({data,isCar,x,y});
  }
  for(const c of frame.cars) collect(c,true);
  for(const p of frame.pedestrians) collect(p,false);
  draw.sort((a,b)=>b.y-a.y);
  for(const {data,isCar,x,y} of draw) {
    if(isCar) car(g,view.project,x,y,data.angle-view.angle+Math.PI/2,data,frame.tick,data.id===frame.selectedCarId);
    else person(g,view.project,x,y,data,frame.tick);
  }
  for(const {index,top,k} of view.heads) signal(g,...top,k,frame.lights[index]);
}
