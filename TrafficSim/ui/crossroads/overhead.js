// Canvas coordinates are metres, with +x east and +y south. All four arms
// share the same geometry, rotated clockwise from the northern approach.
const palettes = ["#f6f9fc", "#4b91ea", "#f6ad42", "#d6e2ee", "#2eaaa2", "#ef684e"];
const cardinal = ["北", "东", "南", "西"];
const lamps = {red: "#ff4a49", yellow: "#ffc531", green: "#2fe694"};
const backgrounds = new WeakMap();
const quarter = Math.PI / 2;
const asphalt = "#455264";
const paint = "#edf2f2";

function rect(ctx, color, x, y, w, h, r = 0) {
  ctx.fillStyle = color;
  if (r === 0) return ctx.fillRect(x, y, w, h);
  ctx.beginPath();
  // arcTo also works on WebKit versions without Canvas.roundRect.
  ctx.moveTo(x + r, y);
  ctx.arcTo(x + w, y, x + w, y + h, r);
  ctx.arcTo(x + w, y + h, x, y + h, r);
  ctx.arcTo(x, y + h, x, y, r);
  ctx.arcTo(x, y, x + w, y, r);
  ctx.closePath();
  ctx.fill();
}

function dot(ctx, color, x, y, r) {
  ctx.fillStyle = color;
  ctx.beginPath();
  ctx.arc(x, y, r, 0, Math.PI * 2);
  ctx.fill();
}

function path(ctx, points) {
  ctx.beginPath();
  ctx.moveTo(points[0], points[1]);
  for (let i = 2; i < points.length; i += 2) ctx.lineTo(points[i], points[i + 1]);
}

function stroke(ctx, color, width, points) {
  path(ctx, points);
  ctx.strokeStyle = color;
  ctx.lineWidth = width;
  ctx.stroke();
}

function shape(ctx, color, points) {
  path(ctx, points);
  ctx.fillStyle = color;
  ctx.fill();
}

export function tree(ctx, x, y, r, variety) {
  const [dark, mid, bright] = [
    ["#348268", "#4c9a74", "#70b77c"],
    ["#4e9063", "#70ad68", "#97c875"],
    ["#2e7b6c", "#449881", "#6fb596"],
  ][variety];
  ctx.save();
  ctx.translate(x, y);
  ctx.scale(r, r);
  dot(ctx, "#18443719", .27, .47, 1.06);
  dot(ctx, "#194a3830", .23, .39, .98);
  dot(ctx, dark, 0, .08, .95);
  for (let i = 0; i < 6; i++) {
    const a = i * Math.PI / 3 + variety;
    const dx = .56 * Math.cos(a), dy = .56 * Math.sin(a);
    dot(ctx, dy > .2 ? dark : mid, dx, dy, .46);
    dot(ctx, mid, dx * .91 - .03, dy * .91 - .06, .41);
  }
  dot(ctx, bright, -.26, -.32, .55);
  dot(ctx, bright, .23, -.27, .36);
  dot(ctx, bright, -.47, .05, .3);
  dot(ctx, "#ffffff25", -.34, -.51, .17);
  dot(ctx, "#ffffff30", -.07, -.50, .09);
  dot(ctx, "#ffffff1e", -.53, -.22, .07);
  ctx.restore();
}

// Adjacent city blocks. Keep permanent fixtures clear of the crossing mouths.
export function roof(ctx, x, y, width, height, solar) {
  rect(ctx, "#30455332", x + .45, y + .95, width + .42, height + .25, .36);
  rect(ctx, "#a4aeab", x, y + .32, width, height, .28);
  rect(ctx, "#f6f6eb", x, y, width, height, .28);
  rect(ctx, "#bfc9ca", x + .28, y + .28, width - .56, height - .56, .18);
  rect(ctx, "#d7dedc", x + .47, y + .51, width - .83, height - .85, .15);
  if (solar) {
    for (let row = 0; row < 2; row++) {
      for (let col = 0; col < 6; col++) {
        const px = x + 1.1 + col * 1.04, py = y + 1 + row * 2;
        rect(ctx, "#81979f", px, py + .18, .97, 1.8);
        rect(ctx, "#547185", px, py, .97, 1.8);
        rect(ctx, "#75909f", px + .06, py + .08, .84, .77);
      }
    }
  }
  for (let i = 0; i < 2; i++) {
    const px = x + 1 + i * 2.13, py = y + height - 3;
    rect(ctx, "#879ca84a", px + .21, py + .31, 1.84, 1.85, .16);
    rect(ctx, "#f5f7ef", px, py, 1.85, 1.85, .14);
    dot(ctx, "#819299", px + .93, py + .93, .68);
    dot(ctx, "#b5c2c7", px + .93, py + .93, .47);
    dot(ctx, "#8699a4", px + .93, py + .93, .16);
  }
}

function block(ctx, i, extent) {
  // This quadrant extends towards the south-east in local coordinates.
  const end = extent + 4;
  rect(ctx, "#1e313f45", 7.05, 7.05, end, end, 2.55);
  rect(ctx, "#fcfaf0", 7.2, 7.2, end, end, 2.35);
  rect(ctx, "#c9d1cf", 7.51, 7.51, end, end, 2.04);
  for (let d = 9.6; d < end; d += 1.48) {
    rect(ctx, "#60778831", d, 7.51, .055, end);
    rect(ctx, "#60778831", 7.51, d, end, .055);
  }
  rect(ctx, "#e9ece1", 11.75, 11.75, end, end, 2.4);
  rect(ctx, "#91bf92", 12.04, 12.04, end, end, 2.14);
  rect(ctx, "#b0d5a3", 12.24, 12.24, end, end, 2);
  // Paved walks and low hedges.
  rect(ctx, "#e4e7d7", 18.35, 12, 1.85, end);
  rect(ctx, "#e4e7d7", 12, 18.35, end, 1.85);
  rect(ctx, "#679f71", 12.85, 20.9, 1.12, 7.8, .56);
  rect(ctx, "#679f71", 21.4, 12.86, 11.6, 1.12, .56);
  rect(ctx, "#83b46c", 21.43, 12.86, 11.45, .8, .4);
  if (i % 2 === 0) {
    roof(ctx, 21.25, 21.15, 18.8, 9.6, true);
  } else {
    roof(ctx, 29.65, 21.25, 14.8, 9.6, false);
    // A small circular plaza and water feature.
    dot(ctx, "#dfe6d7", 24.7, 24.6, 4.8);
    dot(ctx, "#94a9a4", 24.7, 24.7, 3.51);
    dot(ctx, "#f7f8ef", 24.7, 24.5, 3.47);
    dot(ctx, "#5eb5c8", 24.7, 24.5, 3.14);
    dot(ctx, "#8ad2d9", 24.7, 24.5, 2.83);
    dot(ctx, "#b7e6e6", 24.7, 24.5, 1.82);
    dot(ctx, "#f8fbed", 24.7, 24.5, .78);
    dot(ctx, "#b3d9da", 24.7, 24.5, .46);
  }
  for (let d = 14.8; d < end; d += 5.7) {
    tree(ctx, d, 15.76, d < 16 ? 1.8 : 2.18, (i + Math.floor(d)) % 3);
    if (d >= 20) tree(ctx, 15.69, d + 1.5, 2.1, (i + Math.floor(d) + 1) % 3);
  }
  // Benches beside the paved walk.
  for (const d of [17, 25, 33, 41]) {
    rect(ctx, "#5d735949", d + .15, 17.7, 2.05, .82, .11);
    rect(ctx, "#976e4b", d, 17.55, 2.05, .75, .11);
    rect(ctx, "#e9bb81", d + .07, 17.6, 1.92, .43, .07);
  }
}

function turnArrow(ctx, x, y, turn, straight) {
  ctx.save();
  ctx.translate(x, y);
  ctx.scale(turn, 1);
  if (straight) {
    stroke(ctx, paint, .185, [-.25, -.66, -.25, .48]);
    shape(ctx, paint, [-.25, .76, -.57, .10, .07, .10]);
    stroke(ctx, paint, .185, [-.25, -.32, .67, -.32]);
    shape(ctx, paint, [1.04, -.32, .42, -.64, .42, 0]);
  } else {
    stroke(ctx, paint, .235, [-.45, -1.13, -.45, .57, .5, .57]);
    shape(ctx, paint, [1.07, .57, .22, .08, .22, 1.06]);
  }
  ctx.restore();
}

function arm(ctx, extent) {
  // Inbound lanes for traffic from the north lie on the left of the screen.
  rect(ctx, "#ffffff06", -7.2, -extent, 14.4, extent - 9.5);
  for (const side of [-1, 1]) {
    const lane = 3.6 * side, edge = 7.02 * side;
    for (let x = 1; x < 7; x += 1.8) {
      rect(ctx, "#1325340f", side * x - .35, -extent, .7, extent - 14.35);
    }
    stroke(ctx, "#d8e2e5", .1, [edge, -extent, edge, -13.75]);
    stroke(ctx, "#f6c851", .115, [side * .14, -extent, side * .14, -13.88]);
    const solid = side < 0 ? 24.7 : 14;
    if (side < 0) stroke(ctx, paint, .115, [lane, -15, lane, -solid]);
    for (let d = solid + 1.4; d < extent; d += 4.5) {
      stroke(ctx, "#dfe9eecc", .12, [lane, -d, lane, -d - 2.48]);
    }
    // Accessible curb ramps and drainage grates.
    rect(ctx, "#d8bd74", side > 0 ? 7.34 : -7.91, -13.5, .57, 4);
    for (let d = 9.72; d < 13.48; d += .27) {
      dot(ctx, "#fff0aa", side * 7.64, -d, .08);
    }
    for (let d = 14.44; d < extent; d += 13.1) {
      rect(ctx, "#334251", side * 6.77 - .14, -d, .28, .76, .06);
      for (let j = 0; j < 4; j++) rect(ctx, "#6c7781", side * 6.77 - .12, -d + .08 + j * .17, .24, .05);
    }
  }
  rect(ctx, paint, -7.09, -15.17, 6.93, .34);
  // Zebra stripes terminate at the exact curbs.
  for (let i = 0; i < 15; i++) rect(ctx, "#f1f4f1", (i - 7) * .956 - .277, -13.5, .554, 4);
  for (let y = 20.26; y < extent; y += 12) {
    turnArrow(ctx, -1.8, -y, 1, true);
    turnArrow(ctx, -5.4, -y, -1, true);
  }
  // A single-car left-turn bay, aligned with the inner approach lane.
  rect(ctx, "#afc6e31a", -3.24, -8.76, 2.88, 5.59, .16);
  ctx.setLineDash([.68, .49]);
  stroke(ctx, "#dfeaf5", .135, [-3.24, -8.76, -3.24, -3.17, -.36, -3.17, -.36, -8.76]);
  ctx.setLineDash([]);
  turnArrow(ctx, -1.91, -5.9, 1, false);
}

function intersection(ctx, extent) {
  rect(ctx, asphalt, -extent, -extent, 2 * extent, 2 * extent);
  for (let i = 0; i < 4; i++) {
    ctx.save();
    ctx.rotate(quarter * i);
    block(ctx, i, extent);
    arm(ctx, extent);
    ctx.restore();
  }
}

// Draw labels upright even when the arm itself is rotated.
function onArm(ctx, i, x, y, draw) {
  ctx.save();
  ctx.rotate(i * quarter);
  ctx.translate(x, y);
  ctx.rotate(-i * quarter);
  draw(ctx);
  ctx.restore();
}

function directionLabels(ctx) {
  cardinal.forEach((label, i) => onArm(ctx, i, -10.68, -23.45, () => {
    rect(ctx, "#2138503b", -2.28, -1.14, 4.6, 2.66, .85);
    rect(ctx, "#f9fbff", -2.34, -1.31, 4.6, 2.62, .85);
    ctx.save();
    ctx.scale(.1, .1);
    ctx.font = 'bold 15px "Microsoft YaHei", "PingFang SC", "Noto Sans CJK SC", sans-serif';
    ctx.textAlign = "center";
    ctx.fillStyle = "#223d5b";
    const metrics = ctx.measureText(label);
    const offset = (metrics.actualBoundingBoxAscent - metrics.actualBoundingBoxDescent) / 2;
    ctx.fillText(label, -8.4, Number.isFinite(offset) ? offset : 5);
    ctx.restore();
    ctx.translate(.91, 0);
    ctx.rotate(quarter * i);
    ctx.lineJoin = "round";
    ctx.lineCap = "round";
    stroke(ctx, "#3d76be", .18, [0, -.63, 0, .63]);
    stroke(ctx, "#3d76be", .18, [-.47, .12, 0, .63, .47, .12]);
  }));
}

function casing(ctx, w) {
  rect(ctx, "#1a2c4266", -w / 2 + .08, -1.16, w, 2.85, .78);
  rect(ctx, "#eff6f5", -w / 2, -1.42, w, 2.84, .78);
  rect(ctx, "#172436", -w / 2 + .12, -1.3, w - .24, 2.6, .68);
}

function signals(ctx, state) {
  for (let i = 0; i < 4; i++) {
    onArm(ctx, i, -10.69, -17.33, () => {
      casing(ctx, 6.34);
      ["red", "yellow", "green"].forEach((color, j) => {
        const x = (j - 1) * 1.91;
        const active = state.signals[i] === color;
        if (active) dot(ctx, lamps[color] + "40", x, 0, 1.04);
        dot(ctx, active ? lamps[color] : "#435064", x, 0, .76);
        if (active) dot(ctx, "#ffffff66", x - .18, -.27, .19);
      });
    });
    onArm(ctx, i, 11.45, -11.48, () => {
      casing(ctx, 4.83);
      ctx.lineCap = "round";
      ctx.lineJoin = "round";
      for (const go of [false, true]) {
        // Walking and standing silhouettes keep the signals readable without colour.
        const color = go === state.walk[i] ? (go ? lamps.green : lamps.red) : "#526177";
        const x = go ? 1.03 : -1.03;
        dot(ctx, color, x, -.7, .225);
        stroke(ctx, color, .245, [x, -.31, x, .22]);
        if (go) {
          stroke(ctx, color, .19, [x - .56, .06, x - .32, -.28, x, -.31, x + .32, -.01, x + .59, -.19]);
          stroke(ctx, color, .23, [x - .57, .8, x - .31, .58, x, .22, x + .32, .39, x + .48, .8]);
        } else {
          stroke(ctx, color, .195, [x - .4, .25, x - .37, -.2, x, -.31, x + .37, -.2, x + .4, .25]);
          stroke(ctx, color, .225, [x - .25, .82, x - .15, .22, x + .15, .22, x + .25, .82]);
        }
      }
    });
  }
}

// Sprite nose points east. Intent markers are in the car's coordinate frame.
function intent(ctx, turn) {
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  if (turn === "straight") {
    stroke(ctx, "#fff", .185, [-.65, 0, .63, 0]);
    stroke(ctx, "#fff", .185, [.18, -.41, .63, 0, .18, .41]);
  } else if (turn === "uturn") {
    stroke(ctx, "#fff", .165, [-.6,.36,.3,.36,.54,.18,.54,-.14,.34,-.34,-.42,-.34]);
    stroke(ctx, "#fff", .165, [-.13,-.61,-.47,-.34,-.13,-.07]);
  } else {
    ctx.scale(1, turn === "left" ? -1 : 1);
    stroke(ctx, "#fff", .185, [-.62, -.31, .2, -.31, .2, .57]);
    stroke(ctx, "#fff", .185, [-.21, .14, .2, .57, .61, .14]);
  }
}

function carBody(ctx, car, flash) {
  const paint = car.special ? "#fff" : palettes[car.id % palettes.length];
  rect(ctx, "#19293d", -2.2, -.98, 4.4, 1.96, .42);
  rect(ctx, paint, -2.15, -.925, 4.3, 1.85, .38);
  rect(ctx, "#00000019", -2.09, .51, 4.14, .32, .16);
  rect(ctx, "#ffffff70", -1.99, -.83, 3.97, .17, .08);
  for (const s of [-1, 1]) {
    rect(ctx, "#172a3e", .76, s * 1.01 - .12, .3, .24, .09);
    rect(ctx, "#fff5ca", 1.79, .57 * s - .2, .26, .4, .09);
    rect(ctx, car.speed > 0 ? "#c3313e" : "#ff3746", -2.13, .55 * s - .21, .23, .42, .08);
  }
  // Glazing, door sills and bonnet.
  shape(ctx, "#284057", [.85, -.74, 1.44, -.57, 1.44, .57, .85, .74]);
  shape(ctx, "#587087", [.96, -.58, 1.34, -.47, 1.34, -.12, .96, .19]);
  shape(ctx, "#31465b", [-.99, -.72, -1.61, -.56, -1.61, .56, -.99, .72]);
  rect(ctx, "#1d3249", -.85, -.72, 1.57, 1.44, .23);
  ctx.save();
  ctx.translate(-.075, 0);
  intent(ctx, car.turn);
  ctx.restore();
  if (car.special) {
    rect(ctx, "#176bca", -1.98, -.4, .24, .8, .07);
    for (const side of [-1, 1]) {
      const color = side > 0 ? "#ff343c" : "#328aff";
      const active = (side > 0) === flash;
      const y = side * .44;
      if (active) {
        dot(ctx, color + "40", 1, y, 1.08);
        dot(ctx, color + "8f", 1, y, .64);
      }
      rect(ctx, color, .77, y - .4, .49, .8, .09);
      if (active) rect(ctx, "#ffffffc0", .89, y - .21, .2, .42, .08);
    }
  }
}

export function drawCar(ctx, car, tick, base) {
  // Cache bounded combinations of body colour, intent, tail and warning
  // lights. Reuse sprites across queue edits and arbitrary steering angles.
  const flash = car.special && Math.floor(tick / 4) % 2 === 0;
  const model = car.special ? "special" : car.id % palettes.length;
  const key = [model, car.turn, car.speed > 0, flash].join("/");
  let sprite = base.models.get(key);
  if (!sprite) {
    sprite = document.createElement("canvas");
    const unit = Math.ceil(base.scale * 1.5);
    sprite.width = unit * 5;
    sprite.height = unit * 4;
    const stamp = sprite.getContext("2d");
    stamp.setTransform(unit, 0, 0, unit, sprite.width / 2, sprite.height / 2);
    carBody(stamp, car, flash);
    base.models.set(key, sprite);
  }
  ctx.save();
  ctx.translate(car.x + .09, car.y + .16);
  ctx.rotate(car.angle);
  rect(ctx, "#0d192f58", -2.19, -1, 4.47, 2.07, .49);
  ctx.restore();
  ctx.save();
  ctx.translate(car.x, car.y);
  ctx.rotate(car.angle);
  ctx.drawImage(sprite, -2.5, -2, 5, 4);
  ctx.restore();
}

function highlight(ctx, car, width, height) {
  const mint = "#61ffcc";
  ctx.save();
  if (Math.abs(car.x) > width || Math.abs(car.y) > height) {
    // Far-back queue entries can lie outside the viewport. Pin an outward
    // pointer to their actual lane rather than moving the whole camera.
    const x = Math.min(width - 1.4, Math.max(1.4 - width, car.x));
    const y = Math.min(height - 1.4, Math.max(1.4 - height, car.y));
    ctx.translate(x, y);
    ctx.rotate(Math.atan2(car.y - y, car.x - x));
    dot(ctx, "#123e47", 0, 0, 1.17);
    shape(ctx, mint, [.83, 0, -.61, -.78, -.37, 0, -.61, .78]);
  } else {
    ctx.translate(car.x, car.y);
    ctx.rotate(car.angle);
    rect(ctx, "#37ffb922", -2.83, -1.59, 5.66, 3.18, .8);
    rect(ctx, "#10394422", -2.52, -1.34, 5.04, 2.68, .64);
    ctx.strokeStyle = "#103944";
    ctx.lineWidth = .38;
    ctx.stroke();
    ctx.strokeStyle = mint;
    ctx.lineWidth = .22;
    ctx.stroke();
  }
  ctx.restore();
}

export function drawWalker(ctx, person, tick) {
  const color = person.jaywalking ? "#ff4942" : "#ffd237";
  const stride = person.crossing ? .34 * Math.sin(tick * .41 + person.id) : 0;
  ctx.save();
  ctx.translate(person.x, person.y);
  ctx.rotate(person.approach * quarter);
  dot(ctx, "#14263c55", .09, .13, .61);
  if (person.jaywalking) dot(ctx, "#ff463c4c", 0, 0, .92);
  for (const side of [-1, 1]) {
    dot(ctx, "#213048", -side * stride * 1.42, side * .18, .205);
    dot(ctx, "#213048", side * stride, side * .48, .203);
    dot(ctx, color, side * stride, side * .48, .136);
  }
  ctx.rotate(-stride * .54);
  rect(ctx, "#182b42", -.47, -.58, .94, 1.16, .41);
  rect(ctx, color, -.39, -.49, .78, .98, .34);
  dot(ctx, "#372f33", 0, 0, .245);
  dot(ctx, "#a57254", -.04, -.05, .14);
  ctx.restore();
}

function scene(canvas, width, height) {
  const scale = Math.min(width, height) / 60;
  const ground = document.createElement("canvas");
  ground.width = width;
  ground.height = height;
  const ctx = ground.getContext("2d", { alpha: false });
  ctx.setTransform(scale, 0, 0, scale, width / 2, height / 2);
  intersection(ctx, Math.max(width, height) / (2 * scale) + 1);
  directionLabels(ctx);
  return { ground, scale, width, height, models: new Map() };
}

export function drawOverhead(canvas, state) {
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const width = Math.round(canvas.clientWidth * dpr);
  const height = Math.round(canvas.clientHeight * dpr);
  if (!width || !height) return;
  let base = backgrounds.get(canvas);
  if (!base || width !== base.width || height !== base.height ||
      canvas.width !== width || canvas.height !== height) {
    canvas.width = width;
    canvas.height = height;
    base = scene(canvas, width, height);
    backgrounds.set(canvas, base);
  }
  const ctx = canvas.getContext("2d", { alpha: false });
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.drawImage(base.ground, 0, 0);
  const { scale } = base;
  ctx.setTransform(scale, 0, 0, scale, width / 2, height / 2);
  const dx = width / (2 * scale), dy = height / (2 * scale);
  for (const car of state.cars) {
    if (Math.abs(car.x) < dx + 3 && Math.abs(car.y) < dy + 3) drawCar(ctx, car, state.tick, base);
  }
  const selected = state.cars.find(car => car.id === state.selectedCarId);
  if (selected) highlight(ctx, selected, dx, dy);
  for (const person of state.pedestrians) drawWalker(ctx, person, state.tick);
  signals(ctx, state);
  ctx.setTransform(1, 0, 0, 1, 0, 0);
}
