//! The diagram uses east-positive x, south-positive y and 2.5 units/metre.
//! Sample each one-way road once. Both the WebView and the simulator consume
//! the same centre lines, zebra positions and lane paths.
use crate::Turn::{self, *};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const SCALE: f64 = 2.5;
pub const GAP: f64 = 6.0 * SCALE;
pub const HOLD: f64 = 11.0;
pub const NODES: [Point; 9] = [
    Point(164., 690.),
    Point(286., 697.),
    Point(197., 815.),
    Point(276., 891.),
    Point(382., 502.),
    Point(598., 713.),
    Point(472., 717.),
    Point(410., 884.),
    Point(459., 833.),
];

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Point(pub f64, pub f64);
impl Point {
    pub fn offset(self, a: f64, d: f64) -> Self {
        Self(self.0 + d * a.cos(), self.1 + d * a.sin())
    }
    fn lerp(self, b: Self, t: f64) -> Self {
        Self(self.0 + (b.0 - self.0) * t, self.1 + (b.1 - self.1) * t)
    }
    fn distance(self, b: Self) -> f64 {
        (b.0 - self.0).hypot(b.1 - self.1)
    }
    fn angle(self, b: Self) -> f64 {
        (b.1 - self.1).atan2(b.0 - self.0)
    }
}

#[derive(Default)]
struct Line {
    points: Vec<Point>,
    distances: Vec<f64>,
}
impl Line {
    fn len(&self) -> f64 {
        self.distances.last().copied().unwrap_or_default()
    }
    fn push(&mut self, p: Point) {
        let len = if let Some(&q) = self.points.last() {
            let ds = q.distance(p);
            if ds < 0.00001 {
                return;
            }
            self.len() + ds
        } else {
            0.
        };
        self.points.push(p);
        self.distances.push(len);
    }
    fn at(&self, s: f64) -> Point {
        let i = self
            .distances
            .partition_point(|d| *d < s)
            .clamp(1, self.points.len() - 1);
        self.points[i - 1].lerp(
            self.points[i],
            (s - self.distances[i - 1]) / (self.distances[i] - self.distances[i - 1]),
        )
    }
    fn angle(&self, s: f64) -> f64 {
        self.at(s - 1.5).angle(self.at(s + 1.5))
    }
    fn lane(&self, s: f64, shift: f64) -> Point {
        self.at(s)
            .offset(self.angle(s) + std::f64::consts::FRAC_PI_2, shift)
    }
    fn rounded(path: &[Point]) -> Self {
        let mut result = Self::default();
        result.push(path[0]);
        for w in path.windows(3) {
            let (a, b, c) = (w[0], w[1], w[2]);
            let r = 30f64.min(a.distance(b) * 0.47).min(b.distance(c) * 0.47);
            let x = b.offset(b.angle(a), r);
            let y = b.offset(b.angle(c), r);
            for i in 0..=16 {
                let u = i as f64 / 16.;
                result.push(x.lerp(b, u).lerp(b.lerp(y, u), u));
            }
        }
        result.push(*path.last().unwrap());
        result
    }
    fn join(&mut self, to: Point, start_angle: f64, end_angle: f64) {
        let from = *self.points.last().unwrap();
        let span = from.distance(to) * 0.39;
        let b = from.offset(start_angle, span);
        let c = to.offset(end_angle, -span);
        for i in 1..=48 {
            let u = i as f64 / 48.;
            let mid = b.lerp(c, u);
            self.push(
                from.lerp(b, u)
                    .lerp(mid, u)
                    .lerp(mid.lerp(c.lerp(to, u), u), u),
            );
        }
    }
}

#[derive(Serialize, Debug)]
pub struct Zebra {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub node: usize,
    pub inbound: bool,
    pub bay: bool,
    #[serde(skip)]
    pub second: bool,
}
#[derive(Serialize)]
pub struct Map {
    pub roads: Vec<Vec<Point>>,
    pub nodes: [Point; 9],
    pub crossings: Vec<Zebra>,
    pub paths: [BTreeMap<&'static str, Vec<Point>>; 8],
}

struct Edge {
    from: usize,
    to: usize,
    line: Line,
    start: f64,
    end: f64,
    outgoing: Option<usize>,
    incoming: Option<usize>,
}

fn roads() -> Vec<Edge> {
    let n = |i: usize| NODES[i - 1];
    let p = Point;
    // Zero denotes a network boundary. Source order is north, east, south, west.
    let add = |from, to, pts: &[Point], near, far| {
        let line = Line::rounded(pts);
        Edge {
            from,
            to,
            start: near,
            end: line.len() - far,
            line,
            outgoing: None,
            incoming: None,
        }
    };
    vec![
        add(
            0,
            1,
            &[p(309., 352.), p(303., 463.), p(255., 564.), n(1)],
            0.,
            28.,
        ),
        add(0, 6, &[p(744., 723.), n(6)], 0., 29.),
        add(0, 8, &[p(381., 1060.), p(384., 968.), n(8)], 0., 30.),
        add(
            0,
            3,
            &[p(-60., 737.), p(43., 751.), p(119., 778.), n(3)],
            0.,
            40.,
        ),
        add(5, 0, &[n(5), p(378., 375.)], 28., 0.),
        add(
            9,
            0,
            &[n(9), p(537., 801.), p(597., 786.), p(710., 784.)],
            23.,
            0.,
        ),
        add(4, 0, &[n(4), p(299., 951.), p(303., 1026.)], 29., 0.),
        add(1, 0, &[n(1), p(-20., 678.)], 28., 0.),
        add(1, 3, &[n(1), p(161., 727.), p(176., 777.), n(3)], 27., 39.),
        add(3, 2, &[n(3), n(2)], 27., 28.),
        add(2, 5, &[n(2), p(342., 615.), n(5)], 29., 28.),
        add(6, 5, &[n(6), n(5)], 30., 29.),
        add(6, 7, &[n(6), n(7)], 29., 28.),
        add(7, 2, &[n(7), n(2)], 47., 28.),
        add(2, 1, &[n(2), n(1)], 28., 27.),
        add(3, 4, &[n(3), p(243., 863.), n(4)], 29., 27.),
        add(
            7,
            4,
            &[n(7), p(370., 756.), p(336., 778.), p(298., 831.), n(4)],
            49.,
            28.,
        ),
        add(4, 8, &[n(4), p(335., 908.), p(376., 900.), n(8)], 29., 29.),
        add(8, 9, &[n(8), n(9)], 26., 22.),
        // Dedicated single-lane U-turn. Only its return end has a zebra.
        add(
            7,
            9,
            &[
                n(7),
                p(447., 754.),
                p(406., 779.),
                p(396., 817.),
                p(419., 834.),
                n(9),
            ],
            57.,
            27.,
        ),
    ]
}

#[derive(Debug)]
pub struct Gate {
    pub node: usize,
    pub departure: usize,
    pub input: Option<usize>,
    pub output: Option<usize>,
    pub entry: f64,
    pub exit: f64,
    pub left: bool,
    pub right: bool,
}
impl Gate {
    pub fn stop(&self) -> f64 {
        self.entry - HOLD
    }
    pub fn clear(&self) -> f64 {
        self.exit + HOLD
    }
}

pub struct Path {
    pub gates: Vec<Gate>,
    line: Line,
}
impl Path {
    pub fn pose(&self, s: f64) -> (Point, f64) {
        (self.line.at(s), self.line.angle(s))
    }
    pub fn len(&self) -> f64 {
        self.line.len()
    }
}

fn route(edges: &[Edge], arm: usize, lane: usize, turn: Turn) -> Option<Path> {
    if matches!((lane, turn), (0, Right) | (1, Left | Uturn)) {
        return None;
    }
    let nodes: &[usize] = match (arm, turn) {
        (0, Left) => &[1, 3, 4, 8, 9],
        (0, Straight) => &[1, 3, 4],
        (0, Right) => &[1],
        (1, Left) => &[6, 7, 4],
        (1, Straight) => &[6, 7, 2, 1],
        (1, Right) => &[6, 5],
        (1, Uturn) => &[6, 7, 9],
        (2, Straight) if lane == 0 => &[8, 9],
        (2, Right) => &[8, 9],
        (3, Left) => &[3, 2, 5],
        (3, Straight) => &[3, 4, 8, 9],
        (3, Right) => &[3, 4],
        _ => return None,
    };
    let mut line = Line::default();
    let mut gates = Vec::new();
    let mut current = arm;
    let shift = |id| {
        if id == edges.len() - 1 {
            0.
        } else {
            lane as f64 * 9. - 4.5
        }
    };
    for (k, &node) in nodes.iter().enumerate() {
        let next = nodes.get(k + 1).copied().unwrap_or(0);
        let out = edges
            .iter()
            .position(|r| r.from == node && r.to == next)
            .unwrap();
        let (a, b) = (&edges[current], &edges[out]);
        // Off-screen queues extend along the initial tangent, never into the junction.
        let count = ((a.end - a.start) / 2.).ceil() as usize;
        for j in 0..=count {
            line.push(a.line.lane(
                a.start + (a.end - a.start) * j as f64 / count as f64,
                shift(current),
            ));
        }
        let entry = line.len();
        let left = matches!(
            (arm, turn, node),
            (0, Left, 4) | (1, Left | Uturn, 7) | (3, Left, 3)
        );
        let right = turn == Right && matches!((arm, node), (0, 1) | (1, 6) | (2, 8) | (3, 4));
        let angle = a.line.angle(a.end);
        if left {
            line.push(line.at(entry).offset(angle, HOLD));
        }
        line.join(
            b.line.lane(b.start, shift(out)),
            angle,
            b.line.angle(b.start),
        );
        gates.push(Gate {
            node,
            departure: out,
            input: a.incoming,
            output: b.outgoing,
            entry,
            exit: line.len(),
            left,
            right,
        });
        current = out;
    }
    let end = &edges[current];
    for n in 1..=100 {
        line.push(end.line.lane(
            end.start + (end.end - end.start) * n as f64 / 100.,
            shift(current),
        ));
    }
    Some(Path { gates, line })
}

struct Network {
    map: Map,
    routes: Vec<(usize, Turn, Path)>,
}
fn network() -> &'static Network {
    static DATA: OnceLock<Network> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut roads = roads();
        let mut map = Map {
            roads: roads.iter().map(|r| r.line.points.clone()).collect(),
            nodes: NODES,
            crossings: vec![],
            paths: Default::default(),
        };
        for edge in &mut roads {
            for (node, s, inbound) in [(edge.from, edge.start, false), (edge.to, edge.end, true)] {
                if node == 0
                    || (node == 9 && edge.from != 7)
                    || (!inbound && edge.from == 7 && edge.to == 9)
                {
                    continue;
                }
                let Point(x, y) = edge.line.at(s);
                let bay = inbound && matches!((edge.from, node), (0, 3) | (3, 4) | (6, 7));
                let second = inbound
                    && matches!(
                        (edge.from, node),
                        (2, 1) | (7, 2) | (1, 3) | (7, 4) | (6, 5) | (4, 8)
                    );
                let slot = if inbound {
                    &mut edge.incoming
                } else {
                    &mut edge.outgoing
                };
                *slot = Some(map.crossings.len());
                map.crossings.push(Zebra {
                    x,
                    y,
                    angle: edge.line.angle(s),
                    node,
                    inbound,
                    bay,
                    second,
                });
            }
        }
        assert_eq!(map.crossings.len(), 29);
        let mut routes = Vec::new();
        for (lane, paths) in map.paths.iter_mut().enumerate() {
            for (turn, name) in [
                (Straight, "straight"),
                (Left, "left"),
                (Right, "right"),
                (Uturn, "uturn"),
            ] {
                if let Some(path) = route(&roads, lane / 2, lane % 2, turn) {
                    let start = path.gates[0].stop();
                    let n = ((path.len() - start) / 5.).ceil() as usize;
                    paths.insert(
                        name,
                        (0..=n)
                            .map(|i| {
                                path.line
                                    .at(start + (path.len() - start) * i as f64 / n as f64)
                            })
                            .collect(),
                    );
                    routes.push((lane, turn, path));
                }
            }
        }
        Network { map, routes }
    })
}
pub fn map() -> &'static Map {
    &network().map
}
pub fn path(lane: usize, turn: Turn) -> Option<&'static Path> {
    network()
        .routes
        .iter()
        .find(|(l, t, _)| *l == lane && *t == turn)
        .map(|r| &r.2)
}
