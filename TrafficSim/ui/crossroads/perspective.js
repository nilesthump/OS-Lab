// Four fixed pinhole cameras. Coordinates in a camera's local frame are
// x = right, y = away from the camera, z = height, all in metres.
const views = new WeakMap();
const C = [1, 0, -1, 0], S = [0, 1, 0, -1];
const colors = ["#f6f9fc", "#4b91ea", "#f6ad42", "#d6e2ee", "#2eaaa2", "#ef684e"];
const TAU = Math.PI * 2;
const white = "#edf2f2";
const lights = {red: "#ff4653", yellow: "#ffca38", green: "#36f2a2"};

function poly(g, points, fill) {
  g.beginPath();
  for (const [x, y] of points) g.lineTo(x, y);
  g.closePath();
  g.fillStyle = fill;
  g.fill();
}
function line(g, a, b, color, width) {
  g.beginPath();
  g.moveTo(...a);
  g.lineTo(...b);
  g.lineWidth = width;
  g.strokeStyle = color;
  g.stroke();
}
function oval(g, [x, y], rx, ry, color) {
  g.beginPath();
  g.ellipse(x, y, rx, ry, 0, 0, TAU);
  g.fillStyle = color;
  g.fill();
}
function rect(g, p, x, y, w, l, color, z = 0) {
  poly(g, [p(x,y,z), p(x+w,y,z), p(x+w,y+l,z), p(x,y+l,z)], color);
}
function tint(color, k) {
  const n = parseInt(color.slice(1), 16);
  return 'rgb(' + [n >> 16, n >> 8 & 255, n & 255].map(v => Math.round(v*k)).join(',') + ')';
}
function arm(p, i) {
  return (x,y,z) => p(C[i]*x + S[i]*y, C[i]*y - S[i]*x, z);
}

function camera(canvas, approach, width, height) {
  const unit = Math.min(height, width / 1.27);
  const tilt = 0.565, forward = Math.sqrt(1 - tilt*tilt);
  const focal = unit * 1.70;
  const project = (x,y,z=0) => {
    const scale = focal / (63 + forward*y - tilt*z);
    return [width*0.5 + x*scale, height*0.445 - (tilt*y + forward*z)*scale];
  };
  const road = canvas.ownerDocument.createElement("canvas");
  road.width = width;
  road.height = height;
  const g = road.getContext("2d");
  const asphalt = g.createLinearGradient(0,0,0,height);
  asphalt.addColorStop(0,"#637381");
  asphalt.addColorStop(0.55,"#465460");
  asphalt.addColorStop(1,"#35444f");
  g.fillStyle = asphalt;
  g.fillRect(0,0,width,height);

  // Deterministic stippling. The static scene is rasterised only on resize.
  let seed = 421;
  const rnd = () => (seed = Math.imul(seed, 16807) >>> 0) / 4294967296;
  g.fillStyle = "#ffffff0c";
  for (let i = 0; i < 7500; i++) {
    g.fillRect(rnd()*width, rnd()*height, rnd()*1.9, rnd()*1.6);
  }

  for (let i = 0; i < 4; ++i) markings(g, arm(project,i));
  for (const x of [-1,1]) for (const y of [1,-1]) {
    // Anchor the buildings and landscaping to their world quadrant.
    const corner = (approach + (x > 0 ? (y > 0 ? 1 : 2) : (y > 0 ? 0 : 3))) % 4;
    block(g,project,x,y,corner);
  }

  const haze = g.createLinearGradient(0,0,0,height*.32);
  haze.addColorStop(0,"#d8edf540");
  haze.addColorStop(1,"#d8edf500");
  g.fillStyle = haze;
  g.fillRect(0,0,width,height*.32);
  return {road, project, approach, width, height, unit};
}

function markings(g,p) {
  for (const x of [-.14,.14]) {
    rect(g,p,x-.065,-58,.13,44.12,"#f6c851");
  }
  for (const x of [-3.6,3.6]) {
    if (x>0) rect(g,p,x-.065,-24.7,.13,9.7,white);
    for (let y=x>0?-26.1:-15.4; y>-57; y-=4.5) rect(g,p,x-.06,y-2.48,.12,2.48,white);
  }
  for (const x of [-7,7]) rect(g,p,x-.07,-58,.14,44.1,"#d5ddda");
  rect(g,p,.1,-15.21,6.96,.4,white);
  for (let i=-7; i<=7; ++i) rect(g,p,i*.956-.277,-13.5,.554,4,white);

  // The near entry has the median on its left and the kerb on its right.
  for (const y of [-20.26,-32.26,-44.26]) {
    for (const [x,turn] of [[1.8,-1],[5.4,1]]) {
      rect(g,p,x-.14,y-2,.28,3.1,white);
      poly(g,[p(x-.69,y+.69),p(x,y+2.18),p(x+.69,y+.69)],white);
      rect(g,p,x,y-.57,.88*turn,.28,white);
      poly(g,[p(x+.69*turn,y+.12),p(x+1.36*turn,y-.43),p(x+.69*turn,y-1.02)],white);
    }
  }
  // Dashed left-turn holding box between the zebra and centre.
  rect(g,p,.36,-8.76,2.88,5.59,"#afc6e31a");
  for (const x of [.36,3.24]) {
    for (let i=0;i<5;i++) rect(g,p,x-.058,-8.76+i*1.17,.116,.66,"#edf1f2d9");
  }
  for (let i=0;i<3;i++) rect(g,p,.34+i*1.07,-3.27,.79,.14,white);
  poly(g,[[2,-7.64],[2,-5.69],[1.46,-5.69],[1.46,-5.14],[.58,-5.84],
    [1.46,-6.55],[1.46,-6],[1.7,-6],[1.7,-7.64]].map(a=>p(...a)),"#eef1f1df");
}

function building(g,p,x,y,w,l,h,accent,solar=false) {
  // Inputs are positive distances to both roads; p mirrors these coordinates.
  const pane = "#657f90";
  poly(g,[p(x,y),p(x+w,y),p(x+w,y,h),p(x,y,h)],"#a8bbc6");
  poly(g,[p(x,y),p(x,y+l),p(x,y+l,h),p(x,y,h)],"#b7c7ce");
  for (let z=1; z<h-1; z+=2.85) {
    for (let u=.55; u<w-.8; u+=1.8) {
      poly(g,[p(x+u,y,z),p(x+u+1.1,y,z),p(x+u+1.1,y,z+1.3),p(x+u,y,z+1.3)],pane);
    }
    for (let v=.55; v<l-.8; v+=1.8) {
      poly(g,[p(x,y+v,z),p(x,y+v+1.1,z),p(x,y+v+1.1,z+1.3),p(x,y+v,z+1.3)],pane);
    }
  }
  poly(g,[p(x,y,h-.42),p(x+w,y,h-.42),p(x+w,y,h),p(x,y,h)],accent);
  poly(g,[p(x,y,h-.42),p(x,y+l,h-.42),p(x,y+l,h),p(x,y,h)],accent);
  rect(g,p,x,y,w,l,"#f5f0de",h);
  rect(g,p,x+.35,y+.35,w-.7,l-.7,"#bccad0",h);
  if (solar) {
    for(let i=0;i<6;i++) for(let j=0;j<2;j++) {
      const u=x+1.1+i*1.04, v=y+1+j*2;
      rect(g,p,u,v,.97,1.8,"#547185",h+.17);
      rect(g,p,u+.06,v+.08,.84,.77,"#75909f",h+.19);
    }
  }
  y += l-4.35;
  for (const dx of [1.1,3.36]) {
    rect(g,p,x+dx+.26,y+1.2,2,2.4,"#9aadba",h);
    rect(g,p,x+dx,y+1.4,2,2.4,"#e4edec",h+.25);
    for(let i=0;i<5;i++) rect(g,p,x+dx+.25,y+1.8+.33*i,1.5,.16,"#849ca7",h+.26);
  }
}

function tree(g,p,x,y,k) {
  const s = Math.abs(p(x+1,y)[0]-p(x,y)[0]);
  const r = s*(1.65 + .19*(k%3));
  oval(g,p(x+.78,y-.5),r*1.23,r*.76,"#1d40354d");
  line(g,p(x,y),p(x,y,2.3),"#705945",.29*s);
  const [u,v] = p(x,y,3.25);
  oval(g,[u,v],r,r*.95,"#22755b");
  oval(g,[u-.1*r,v-.12*r],.92*r,.82*r,k%2 ? "#50a86c" : "#63b66f");
  oval(g,[u+.38*r,v-.26*r],r*.5,r*.51,k%2 ? "#5fb36f" : "#82c675");
  oval(g,[u-.36*r,v-.44*r],r*.55,r*.44,k%2 ? "#90cb75" : "#a1d476");
  oval(g,[u-.4*r,v+.27*r],r*.35,r*.28,"#7fc27899");
}

function block(g,project,sx,sy,index) {
  const p = (x,y,z) => project(x*sx,y*sy,z);
  // Rounded curb, raised paving, edging and tactile strips.
  function corner(t,fill,z) {
    const points=[p(t,62,z),p(62,62,z),p(62,t,z)];
    for(let i=0;i<=12;i++) {
      const a=i*Math.PI/24;
      points.push(p(10.8-(10.8-t)*Math.sin(a),10.8-(10.8-t)*Math.cos(a),z));
    }
    poly(g,points,fill);
  }
  corner(7.15,"#84969f",0);
  corner(7.23,"#f9f6eb",.13);
  corner(7.53,"#d1d5cf",.13);
  for(let i=9.5;i<61;i+=2.15) {
    const start = i<10 ? 8.06 : 7.53;
    rect(g,p,i,start,.044,11,"#b7c2bf",.14);
    rect(g,p,start,i,11,.044,"#b7c2bf",.14);
  }
  rect(g,p,7.84,9.83,.5,3.44,"#e9b843",.14);
  rect(g,p,9.83,7.84,3.44,.5,"#e9b843",.14);
  rect(g,p,11.75,11.75,50,50,"#eef0df",.15);
  rect(g,p,12.04,12.04,50,50,"#9dcc92",.16);
  rect(g,p,18.35,12.04,1.85,50,"#e0dfc8",.17);
  rect(g,p,12.04,18.35,50,1.85,"#e0dfc8",.17);
  const q = sx === sy ? (x,y,z) => p(y,x,z) : p;
  const accent = ["#547e9b","#e89b66","#448e83","#6d8eb8"][index];
  const high = 7 + index*.56;
  for (const y of (sy>0 ? [46,32] : [32])) {
    for(const x of [42,21.25]) building(g,q,x,y,18,11,high,accent);
  }
  if (index%2===0) {
    building(g,q,21.25,21.15,18.8,9.6,high,accent,true);
  } else {
    building(g,q,29.65,21.25,14.8,9.6,high,accent);
    const center=q(24.7,24.6,.17);
    const r=Math.abs(p(25.7,24.6)[0]-p(24.7,24.6)[0]);
    for(const [size,shade] of [[4.8,"#dfe6d7"],[3.5,"#758e94"],[3.3,"#f7f8ef"],[3.1,"#5eb5c8"],[2.7,"#8ad2d9"],[1.9,"#b7e6e6"]])
      oval(g,center,size*r,size*r*(sy > 0 ? .46 : .73),shade);
    line(g,center,q(24.7,24.6,1.7),"#fafef8",r*.46);
    oval(g,q(24.7,24.6,1.7),r*.68,r*.33,"#f6fbf7");
  }
  rect(g,q,12.85,20.9,1.12,7.8,"#679f71",.35);
  rect(g,q,21.4,12.86,11.6,1.12,"#679f71",.35);
  for (const u of [17,25,33,41]) {
    rect(g,q,u,17.55,2.05,.75,"#976e4b",.45);
    rect(g,q,u,17.55,2.05,.5,"#e9bb81",.56);
  }
  const trees = [];
  const add=(x,y,k)=>trees.push(sx===sy ? [y,x,k] : [x,y,k]);
  for(let i=0;i<8;i++) {
    const d = 14.8+5.7*i;
    add(d,15.76,index+i);
    if (i>0) add(15.69,d+1.5,index+i+1);
  }
  trees.sort((a,b)=>(b[1]-a[1])*sy);
  for(const args of trees) tree(g,p,...args);
}

// The perimeter is ordered counter-clockwise in local vehicle coordinates.
// Back-face culling keeps the visible flank correct throughout a turn.
export function car(g,project,x,y,angle,data,tick,selected) {
  const c = Math.cos(angle), s = Math.sin(angle);
  const p = (u,v,h=0) => project(x+s*u-c*v, y+c*u+s*v, h);
  const paint = data.special ? "#f8fdff" : colors[data.id%6];
  const dark = tint(paint,.65);
  function ring(w,back,front,h,r) {
    return [p(-w+r,back,h),p(w-r,back,h),p(w,back+r,h),p(w,front-r,h),
      p(w-r,front,h),p(-w+r,front,h),p(-w,front-r,h),p(-w,back+r,h)];
  }
  function sides(bottom,top,edge,side) {
    for(let i=0;i<8;++i) {
      const j=(i+1)%8;
      const a=bottom[i], b=bottom[j], d=top[i];
      if ((b[0]-a[0])*(d[1]-a[1]) < (b[1]-a[1])*(d[0]-a[0]))
        poly(g,[a,b,top[j],d],i%4===0 ? edge : side);
    }
  }
  const bottom = ring(.89,-2.11,2.11,.13,.22);
  const belt = ring(.925,-2.15,2.15,.87,.24);
  const glass = ring(.84,-1.65,1.45,.90,.2);
  const roof = ring(.74,-1.01,.66,1.53,.15);
  if(selected) {
    const [cx,cy]=project(x,y,.8);
    const unit=Math.abs(project(x+1,y)[0]-project(x,y)[0]);
    g.beginPath();
    g.ellipse(cx,cy,unit*(1.73+1.04*Math.abs(c)),unit*(1.64+.92*Math.abs(s)),0,0,TAU);
    g.strokeStyle="#143547d9";
    g.lineWidth=unit*.34;
    g.stroke();
    g.strokeStyle="#52ffca";
    g.lineWidth=unit*.2;
    g.stroke();
    g.fillStyle="#52ffca33";
    g.fill();
  }
  poly(g,ring(1.05,-2.26,2.28,0,.28),"#1827368f");
  sides(bottom,belt,dark,tint(paint,.79));
  poly(g,belt,paint);
  sides(glass,roof,"#263e51","#345269");
  poly(g,roof,paint);
  for(const side of [-1,1]) {
    rect(g,p,side*.39,-2.1,side*.39,.17,data.speed<.1?"#ff3939":"#b12f39",.894);
    rect(g,p,side*.38,1.86,side*.41,.18,"#fff9ca",.894);
    line(g,p(side*.75,-.16,1.52),p(side*.84,-.16,.9),dark,.075*Math.abs(project(x+1,y)[0]-project(x,y)[0]));
  }
  rect(g,p,-.61,-.85,1.22,1.28,"#20394e",1.55);
  const turn = data.turn==="straight" ? 0 : data.turn==="left" ? -1 : 1;
  const arrow = data.turn === "uturn" ?
    [[.38,-.67],[.38,.05],[.2,.24],[-.2,.24],[-.38,.05],[-.38,-.27],[-.56,-.27],[-.29,-.63],
     [-.02,-.27],[-.19,-.27],[-.19,0],[-.11,.06],[.11,.06],[.19,0],[.19,-.67]] :
    turn === 0 ?
    [[-.1,-.65],[.1,-.65],[.1,-.1],[.41,-.1],[0,.27],[-.41,-.1],[-.1,-.1]] :
    [[-.26,-.64],[-.26,.01],[.1,.01],[.1,.2],[.48,-.11],[.1,-.45],[.1,-.22],[-.05,-.22],[-.05,-.64]];
  poly(g,arrow.map(([u,v])=>p(turn ? turn*u : u,v,1.56)),"#fff");
  if(data.special) {
    const flash = Math.floor(tick/4)%2;
    rect(g,p,-.86,.32,.86,.35,flash?"#ff8c75":"#fc2438",1.68);
    rect(g,p,0,.32,.86,.35,flash?"#1eb4ff":"#1c54e9",1.68);
    const radius = Math.abs(project(x+1,y)[0]-project(x,y)[0])*.58;
    oval(g,p(flash ? .44 : -.44,.47,1.74),radius,radius*.85,flash?"#6acbff77":"#ff675766");
  }
}

export function person(g,p,x,y,ped,tick) {
  const scale = Math.abs(p(x+1,y)[0]-p(x,y)[0]);
  const stride = ped.crossing ? Math.sin(tick*.34+ped.id)*.29 : .08;
  const foot = p(x,y);
  const shoulder = p(x,y,1.24);
  const hip=p(x,y,.79);
  const shirt = ped.jaywalking ? "#ff4240" : "#ffcf3d";
  oval(g,foot,.43*scale,.17*scale,"#18223366");
  g.lineCap="round";
  for (const side of [-1,1]) {
    line(g,hip,[foot[0]+side*stride*scale,foot[1]],"#182c40",.15*scale);
    line(g,shoulder,[hip[0]+side*(.29+stride*.26)*scale,hip[1]],"#634033",.13*scale);
  }
  line(g,hip,shoulder,"#273742",.57*scale);
  line(g,hip,shoulder,shirt,.465*scale);
  oval(g,p(x,y,1.56),scale*.25,scale*.27,"#392932");
  oval(g,p(x,y,1.5),scale*.17,scale*.18,"#f5b689");
  g.lineCap="butt";
}

function signals(g,view,state) {
  const {project:p,unit,approach} = view;
  const scale=unit/600;
  const screen = (x,y,w,h,r,fill) => {
    g.beginPath();
    if (g.roundRect) g.roundRect(x,y,w,h,r);
    else g.rect(x,y,w,h);
    g.fillStyle=fill;
    g.fill();
  };
  // A single three-aspect head over the lanes facing this camera. Its
  // mast is on the far sidewalk so it never hides the waiting zone.
  const top=p(8.84,14.35,5.65), end=p(2.2,14.35,5.65);
  line(g,p(8.84,14.35),top,"#4f6574",4.6*scale);
  line(g,top,end,"#3a4959",4.2*scale);
  line(g,top,p(6.4,14.35,5.65),"#afbfcc",1.6*scale);
  const [cx,cy] = p(3.6,14.35,5.65);
  screen(cx-33*scale,cy-12.5*scale,66*scale,25*scale,6*scale,"#9db2bc");
  screen(cx-32*scale,cy-11.6*scale,64*scale,23*scale,5*scale,"#162634");
  for(const [i,color] of ["red","yellow","green"].entries()) {
    const at=[cx+(i-1)*20*scale, cy];
    const on=state.signals[approach]===color;
    if(on) oval(g,at,10.2*scale,10.2*scale,lights[color]+"3a");
    oval(g,at,7.3*scale,7.3*scale,on ? lights[color] : "#364958");
    if(on) oval(g,[at[0]-scale*2,at[1]-2*scale],2.8*scale,2.8*scale,"#ffffff64");
  }

  // Pedestrian signal heads at the four distinct crossings.
  for(let i=0; i<4; ++i) {
    const q=arm(p,i);
    const [u,v]=q(8.2,-13.98,2.36);
    const k=scale*(i===0 ? 1.2 : 1);
    line(g,q(8.2,-13.98),[u,v],"#40505a",2.6*k);
    screen(u-6.8*k,v-12.6*k,13.6*k,25.2*k,3*k,"#162735");
    const green=state.walk[(approach+i)%4];
    oval(g,[u,v-5.55*k],4.45*k,4.45*k,green ? "#394a55" : lights.red);
    oval(g,[u,v+5.55*k],4.45*k,4.45*k,green ? lights.green : "#394a55");
  }
}

export function drawPerspective(canvas, state, approach) {
  const dpr=Math.min(globalThis.devicePixelRatio || 1,2);
  const w=Math.round(canvas.clientWidth*dpr), h=Math.round(canvas.clientHeight*dpr);
  if(!w || !h) return;
  let view=views.get(canvas);
  if(!view || view.approach!==approach || view.width!==w || view.height!==h || canvas.width!==w || canvas.height!==h) {
    canvas.width=w;
    canvas.height=h;
    view=camera(canvas,approach,w,h);
    views.set(canvas,view);
  }
  if(view.previous===state && view.tick===state.tick && view.selected===state.selectedCarId) return;
  view.previous=state;
  view.tick=state.tick;
  view.selected=state.selectedCarId;
  const g=canvas.getContext("2d");
  const p=view.project;
  g.drawImage(view.road,0,0);
  const entities=[];
  const gather = (entity,vehicle) => {
    const x=-entity.x*C[approach]-entity.y*S[approach];
    const y=-entity.x*S[approach]+entity.y*C[approach];
    // Clip before projection. Long queues behind the camera would otherwise
    // invert their depth and appear on the opposite side of the road.
    if(y < -40) return;
    const [u,v]=p(x,y);
    const pad=view.unit*.195;
    if(u>=-pad && u<=w+pad && v>=-pad && v<=h+pad) entities.push({entity,vehicle,x,y});
  };
  for(const c of state.cars) gather(c,true);
  for(const ped of state.pedestrians) gather(ped,false);
  entities.sort((a,b)=>b.y-a.y);
  for (const {entity,vehicle,x,y} of entities) {
    if(vehicle) car(g,p,x,y,entity.angle-approach*Math.PI/2,entity,state.tick,entity.id===state.selectedCarId);
    else person(g,p,x,y,entity,state.tick);
  }
  signals(g,view,state);
}
