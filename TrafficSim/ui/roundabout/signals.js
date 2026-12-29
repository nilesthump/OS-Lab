import {disc,trace} from './surface.js';

const lightColors = {red:'#ff4547', yellow:'#ffcb35', green:'#21f89f'};
const colors = Object.keys(lightColors);
const positions=new WeakMap();

// Pick a pole on a free kerb, rather than obscuring a neighbouring queue
// when two zebra crossings meet at an acute angle.
export function placeSignals(map) {
  if(positions.has(map)) return positions.get(map);
  const poles=[];
  const samples=[];
  map.roads.forEach((points,j)=>{
    const width=j===map.roads.length-1?4.5:9;
    for (let i=1;i<points.length;i++) {
      const [x,y]=points[i-1],dx=points[i][0]-x,dy=points[i][1]-y;
      const n=Math.ceil(Math.hypot(dx,dy)/4);
      for(let q=0;q<n;q++) samples.push([x+q*dx/n,y+q*dy/n,width]);
    }
  });
  for(const c of map.crossings) {
    const co=Math.cos(c.angle), si=Math.sin(c.angle), half=c.node===9?4.5:9;
    let best;
    for(const side of [1,-1]) for(const along of [-7,7,-12,12,-17,17]) {
      for(const edge of [half+10,half+15,half+21]) {
        const x=c.x+co*along-si*edge*side;
        const y=c.y+si*along+co*edge*side;
        let score=Math.abs(along)+edge;
        if(poles.some(p=>Math.abs(x-p.x)<24 && Math.abs(y-p.y)<12)) score+=2000;
        if(map.crossings.some(p=>Math.abs(x-p.x)<21 && Math.abs(y-p.y)<17)) score+=50;
        for(const [a,b,w] of samples) {
          const u=Math.max(0,Math.abs(x-a)-10),v=Math.max(0,Math.abs(y-b)-4);
          if (u*u+v*v<(w+1)**2) {score+=200;break;}
        }
        if(!best || score<best.score) best={x,y,score,
          base:[c.x+co*along-si*(half+1)*side,c.y+si*along+co*(half+1)*side]};
      }
    }
    poles.push(best);
  }
  positions.set(map,poles);
  return poles;
}

// Draw at screen scale. Zooming far enough reveals the walking and standing
// silhouettes as well as the three separate vehicle light aspects.
export function signal(g,x,y,k,light) {
  g.save();
  g.translate(x,y);
  g.scale(k,k);
  g.fillStyle='#172838';
  g.lineWidth=.62;
  g.strokeStyle='#f5fffb';
  g.beginPath();
  if(g.roundRect) g.roundRect(-10.6,-4.2,21.2,8.4,2.7);
  else g.rect(-10.6,-4.2,21.2,8.4);
  g.fill();g.stroke();
  for(let i=0;i<3;i++) {
    const x=-7.62+4.5*i;
    const on=light.signal===colors[i];
    if(on) disc(g,x,0,2.55,lightColors[colors[i]]+'50');
    disc(g,x,0,1.71,on?lightColors[colors[i]]:'#43566c');
    if(on) disc(g,x-.44,-.56,.5,'#ffffff90');
  }
  trace(g,[[4,-3.1],[4,3.1]],.47,'#678196');
  g.lineCap=g.lineJoin='round';
  const color=light.walk?lightColors.green:lightColors.red;
  disc(g,7.27,-2.15,.86,color);
  trace(g,[[7.27,-.9],[7.27,.45]],1.02,color);
  if(light.walk) {
    trace(g,[[5.68,.2],[6.4,-.74],[7.27,-.9],[8.45,-.17],[9.03,-.63]],.73,color);
    trace(g,[[5.69,2.3],[7.27,.45],[8.65,2.37]],.89,color);
  } else {
    trace(g,[[5.94,.48],[6.22,-.78],[8.29,-.78],[8.58,.48]],.74,color);
    trace(g,[[6.73,2.42],[6.92,.45],[7.64,.45],[7.83,2.42]],.86,color);
  }
  g.restore();
}
