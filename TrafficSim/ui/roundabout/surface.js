// One drawing unit is 0.4 m. The map, stop lines and zebra crossings come
// from the same network the Rust engine uses for route reservations.
import {tree, roof} from '../crossroads/overhead.js';

const stripe = '#f5f6ed';
const garden = '#b9d9a9';
const blocks=[
  [-112,516,80,47],[1,511,92,48],[192,470,72,51,.44],
  [10,604,64,38],[113,589,66,47,.54],[665,600,96,58,-.1],
  [518,458,82,45,-.13],[633,463,134,51,-.04],
  [-56,851,82,72,.09],[64,963,97,50,.16],[166,881,62,55,.62],
  [536,865,93,51,-.24],[601,972,99,40,-.4],[722,827,83,43,.1]
];
const pools=[[73,888],[595,634],[258,639],[419,623],[351,842]];

export function disc(g, x, y, r, color) {
  g.fillStyle = color;
  g.beginPath();
  g.arc(x,y,r,0,Math.PI*2);
  g.fill();
}

function box(g,x,y,w,h,color,r=0) {
  g.fillStyle=color;
  if (r && g.roundRect) {
    g.beginPath();
    g.roundRect(x,y,w,h,r);
    g.fill();
  } else g.fillRect(x,y,w,h);
}

export function trace(g, points, width, color) {
  g.beginPath();
  for (const [x,y] of points) g.lineTo(x,y);
  g.strokeStyle=color;
  g.lineWidth=width;
  g.stroke();
}

function plot(g, x, y, w, h, angle=0) {
  g.save();
  g.translate(x,y);
  g.rotate(angle);
  box(g,-12,-12,w+24,h+24,'#9cbda1',8);
  box(g,-11,-11,w+22,h+22,'#e1e5d7',8);
  box(g,-8,-8,w+16,h+16,'#c6d0cb',6);
  // Loading court, roof machinery and solar arrays.
  g.scale(3.3,3.3);
  roof(g,0,0,w/3.3,h/3.3,true);
  const end=w/3.3-3;
  for(let x=9;x<end-3;x+=5) {
    box(g,x+.25,2.4,4.6,2.6,'#aabcbf',.36);
    box(g,x,2,4.6,2.6,'#f6f9f1',.36);
    box(g,x+.3,2.3,4,2,'#b3cbd3',.27);
    trace(g,[[x+1,4],[x+2,2.5]],.31,'#e3f3f4');
  }
  g.restore();
}

function pond(g,x,y) {
  for(const [radius,color] of [[24,'#96bc91'],[23,'#e7ead8'],[16,'#8cacae'],
    [15,'#f3f6ec'],[13.5,'#61b4c4'],[11.8,'#8bd2d5'],[8,'#b8e5e7'],[3.2,'#fffcef']]) {
    disc(g,x,y,radius,color);
  }
}

function scenery(g) {
  // Surround the islands with city blocks. The slight changes in roof
  // orientation make the two sides of each curved approach recognizable.
  box(g,-1200,-850,3500,3200,garden);
  for(const [points,width] of [
    [[[-600,484],[178,484],[270,377],[270,0]],10],
    [[[-600,582],[103,582],[159,505]],7],
    [[[174,485],[175,536],[110,639],[-600,639]],8],
    [[[430,65],[431,481],[518,565],[1020,540]],7],
    [[[544,687],[610,593],[1050,573]],7],
    [[[-500,817],[46,823],[138,858],[217,940],[220,1400]],9],
    [[[131,857],[94,959],[-510,959]],7],
    [[[533,849],[497,886],[469,969],[490,1450]],8],
    [[[474,949],[573,949],[696,901],[1050,890]],7],
  ]) {
    trace(g,points,width+2,'#9ebf9f');
    trace(g,points,width,'#e8e8d6');
  }
  for(const point of blocks) plot(g,...point);
  for(const point of pools) pond(g,...point);
  // Urban furniture on the islands, always behind the roadway layer.
  for(const [x,y,angle] of [[570,619,-.2],[404,595,1.1],[231,637,1.3],[322,839,1.6],
    [95,873,.8],[99,586,.5],[190,724,0],[387,638,.3],[330,744,-.4]]) {
    g.save();
    g.translate(x,y);
    g.rotate(angle);
    box(g,1,1,8,3.5,'#48684644',.7);
    box(g,0,0,8,3,'#a77349',.7);
    box(g,.5,.4,7,1.8,'#ecba7e',.6);
    g.restore();
  }
}

function stripes(g, crossing) {
  const {x,y,angle,node,bay}=crossing;
  const half=node===9?4.5:9;
  g.save();
  g.translate(x,y);
  g.rotate(angle);
  g.lineCap='butt';
  box(g,-3.5,-half,7,2*half,'#344454');
  const n=node===9?5:9;
  for(let i=0;i<n;i++) box(g,-3.5,(i+.5)*2*half/n-half-.57,7,1.14,stripe);
  for(const side of [1,-1]) {
    box(g,-3.5,side*(half+1.17)-.63,7,1.26,'#dfbc57');
    for(let i=-3;i<=3;i++) disc(g,i,side*(half+1.17),.23,'#fff2b2');
  }
  box(g,-6.5,-half+.25,.96,half*2-.5,'#fbfff8');
  if(bay) {
    const y=-4.5;
    box(g,5.5,y-3.15,11,6.3,'#a4cbe628');
    g.setLineDash([1.5,1.15]);
    trace(g,[[5.5,y-3.15],[16.5,y-3.15],[16.5,y+3.15],[5.5,y+3.15]],.47,'#d5e6ec');
    g.setLineDash([]);
    trace(g,[[8.4,y+1.1],[12.3,y+1.1],[12.3,y-1]],.67,stripe);
    g.beginPath();
    g.moveTo(10.8,y-.6); g.lineTo(12.3,y-2.36); g.lineTo(13.8,y-.6);
    g.fillStyle=stripe;
    g.fill();
  }
  g.restore();
}

function arrow(g,x,y,angle) {
  g.save();
  g.translate(x,y);
  g.rotate(angle);
  g.beginPath();
  g.moveTo(-4,-.51);
  for(const [u,v] of [[.2,-.51],[.2,-1.85],[4.2,0],[.2,1.85],[.2,.51],[-4,.51]]) g.lineTo(u,v);
  g.fillStyle='#e1e6ea';
  g.fill();
  g.restore();
}

// Extend the outside approaches to the edge of wide monitors.
function extend(points) {
  const ends=(a,b) => {
    const [x,y]=a;
    if(x>56 && x<634 && y>451 && y<959) return a;
    const k=1050/Math.max(.001,Math.hypot(x-b[0],y-b[1]));
    return [x+k*(x-b[0]),y+k*(y-b[1])];
  };
  return [ends(points[0],points[1]),...points,ends(points.at(-1),points.at(-2))];
}

function streets(g,map) {
  const roads=map.roads.map(extend);
  const turn=roads.pop();
  for(const [padding,color] of [[19,'#89b28c'],[17,'#e7ebdf'],[13,'#cbd4cf'],[3,'#93a3a1'],
    [2,'#faf8ed'],[0,'#445464']]) {
    trace(g,turn,9+padding,color);
    for(const points of roads) trace(g,points,18+padding,color);
  }
  trace(g,turn,9,'#66798a');
  g.setLineDash([5,5]);
  for(const road of roads) trace(g,road,.65,'#dce3eb');
  g.setLineDash([]);
  for(const [x,y] of map.nodes) disc(g,x,y,9,'#445464');
  // Paint arrows at regular distances, skipping conflict areas and crossings.
  for(const [i,road] of map.roads.entries()) {
    const single=i===map.roads.length-1;
    let next=13;
    for(let j=1;j<road.length;j++) {
      const [x,y]=road[j-1], dx=road[j][0]-x,dy=road[j][1]-y;
      const len=Math.hypot(dx,dy);
      for(;next<len;next+=45) {
        const u=x+dx*next/len,v=y+dy*next/len;
        if(map.nodes.some(([a,b])=>(u-a)**2+(v-b)**2<24**2) ||
           map.crossings.some(c=>(c.x-u)**2+(c.y-v)**2<15**2)) continue;
        for(const d of (single?[0]:[-4.5,4.5])) arrow(g,u-dy*d/len,v+dx*d/len,Math.atan2(dy,dx));
      }
      next-=len;
    }
  }
  for(const crossing of map.crossings) stripes(g,crossing);
}

// The camera and overview use the same tree arrangement. Seeded placement
// keeps trees stable as the user zooms and avoids the edges of curved roads.
export function landscape(map) {
  const trees=[];
  const verge=[];
  for(const road of map.roads) {
    for(let i=1;i<road.length;i++) {
      const [x,y]=road[i-1], dx=road[i][0]-x,dy=road[i][1]-y;
      const n=Math.max(1,Math.ceil(Math.hypot(dx,dy)/6));
      for(let j=0;j<n;j++) verge.push([x+dx*j/n,y+dy*j/n]);
    }
  }
  let seed=86427;
  const random=()=> (seed=Math.imul(seed,16807)>>>0)/4294967296;
  function plant(x,y,r) {
    if (pools.some(([u,v])=>(x-u)**2+(y-v)**2<(24+r)**2)) return;
    if (blocks.some(([u,v,w,h,a=0])=>{
      const dx=(x-u)*Math.cos(a)+(y-v)*Math.sin(a);
      const dy=(y-v)*Math.cos(a)-(x-u)*Math.sin(a);
      return dx>-r && dx<w+r && dy>-r && dy<h+r;
    })) return;
    if(verge.some(([u,v])=>(x-u)**2+(y-v)**2<(18+r)**2)) return;
    trees.push([x,y,r,Math.floor(random()*3)]);
  }
  for(const [x,y,dx,dy,n] of [
    [15,661,23,1.4,6],[207,581,9,-18,7],[116,627,10,-17,8],
    [274,400,-1,22,4],[338,384,0,19,11],[426,508,15,14.75,12],
    [397,544,18,17,6],[476,678,18,.3,6],[506,446,22,-2,7],
    [0,790,21,5,6],[70,830,19,9,8],[9,940,19,0,5],
    [209,948,15,12,5],[352,964,0,22,6],[432,921,18,-15,7],
    [633,813,20,-2,7],[529,546,23,-1,7],[94,477,21,-.3,5],
    [302,608,-11,17,5],[343,626,-11,17,3],[283,742,-12,16,4],
    [336,731,-14,12,2],[385,863,-17,9,4],[468,775,-12,13,3],
    [343,797,-10,13,3],[477,939,12,-10,6],[142,938,19,15,4],
    [39,584,20,0,4],[567,684,20,-3,6],[459,472,17,-5,4],
    [323,936,3,21,5],[247,942,1,19,7],[-61,652,20,1.2,3],
    [599,553,18,0,6],[597,943,19,-7,7],[-72,730,0,17,4]
  ]) for(let i=0;i<n;i++) plant(x+i*dx+random()*2,y+i*dy+random()*2,6+2.3*random());
  return trees;
}

export function paintGround(g,map,trees) {
  g.save();
  g.lineCap=g.lineJoin='round';
  scenery(g);
  streets(g,map);
  for(const [x,y,r,k] of trees) tree(g,x,y,r,k);
  g.restore();
}
