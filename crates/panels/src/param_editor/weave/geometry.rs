//! Where nodes, ports and cables are, and what a press lands on.

use studio_plugin::chain::config::NODE_POSITION_MAX;
use studio_plugin::chain::{CableEnds, Chain, ChainNode, NodeId, NodeKind, Port};

use super::config::*;
use super::types::{At, Drag, Hit, Socket};

/// Every port, in the order nodes show them.
const PORTS: [Port; 3] = [Port::Audio, Port::Sidechain, Port::Notes];

/// Width and height of the whole graph.
pub(super) const GRAPH_SIZE: At = [
    NODE_POSITION_MAX[0] + NODE_WIDTH + GRAPH_MARGIN,
    NODE_POSITION_MAX[1] + NODE_TITLE + 3.0 * PORT_ROW + NODE_FOOT + GRAPH_MARGIN,
];

/// A node's place and ports.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Shape {
    pub id: NodeId,
    pub at: At,
    pub inputs: Vec<Port>,
    pub outputs: Vec<Port>,
}

impl Shape {
    /// The shape of `node`. An instrument shows no audio inputs, which it
    /// would not read.
    pub fn new(node: &ChainNode, instrument: bool) -> Self {
        let reads =
            |port: &Port| node.kind.has_input(*port) && (!instrument || *port == Port::Notes);
        Self {
            id: node.id,
            at: node.at,
            inputs: PORTS.into_iter().filter(reads).collect(),
            outputs: PORTS
                .into_iter()
                .filter(|port| node.kind.has_output(*port))
                .collect(),
        }
    }

    pub fn height(&self) -> f32 {
        let rows = self.inputs.len().max(self.outputs.len());
        NODE_TITLE + rows as f32 * PORT_ROW + NODE_FOOT
    }

    /// The middle of a port, if the node has it.
    pub fn port(&self, port: Port, output: bool) -> Option<At> {
        let ports = if output { &self.outputs } else { &self.inputs };
        let row = ports.iter().position(|own| *own == port)?;
        let x = if output { NODE_WIDTH } else { 0.0 };
        Some([
            self.at[0] + x,
            self.at[1] + NODE_TITLE + (row as f32 + 0.5) * PORT_ROW,
        ])
    }

    fn contains(&self, at: At) -> bool {
        (self.at[0]..=self.at[0] + NODE_WIDTH).contains(&at[0])
            && (self.at[1]..=self.at[1] + self.height()).contains(&at[1])
    }

    fn sockets(&self) -> impl Iterator<Item = (Socket, At)> {
        let side = |output: bool| {
            let ports = if output { &self.outputs } else { &self.inputs };
            ports.iter().filter_map(move |port| {
                let socket = Socket {
                    node: self.id,
                    port: *port,
                    output,
                };
                Some((socket, self.port(*port, output)?))
            })
        };
        side(false).chain(side(true))
    }
}

/// A cable as drawn.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Wire {
    pub ends: CableEnds,
    pub gain_db: f32,
    pub points: Vec<At>,
}

/// The graph as drawn, with a node under drag where the pointer has it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Graph {
    pub shapes: Vec<Shape>,
    pub wires: Vec<Wire>,
}

impl Graph {
    pub fn new(chain: &Chain, drag: Option<Drag>, instrument: impl Fn(&ChainNode) -> bool) -> Self {
        let shapes: Vec<Shape> = chain
            .nodes
            .iter()
            .map(|node| {
                let mut shape = Shape::new(node, instrument(node));
                if let Some(Drag::Node { id, at, .. }) = drag
                    && id == node.id
                {
                    shape.at = at;
                }
                shape
            })
            .collect();
        let find = |id: NodeId| shapes.iter().find(|shape| shape.id == id);
        let wires = chain
            .cables
            .iter()
            .filter_map(|cable| {
                let ends = cable.ends;
                let from = find(ends.from)?.port(ends.from_port, true)?;
                let to = find(ends.to)?.port(ends.to_port, false)?;
                Some(Wire {
                    ends,
                    gain_db: cable.gain_db,
                    points: curve(from, to),
                })
            })
            .collect();
        Self { shapes, wires }
    }

    pub fn shape(&self, id: NodeId) -> Option<&Shape> {
        self.shapes.iter().find(|shape| shape.id == id)
    }

    /// The middle of a socket.
    pub fn socket(&self, socket: Socket) -> Option<At> {
        self.shape(socket.node)?.port(socket.port, socket.output)
    }

    /// What lies at `at`: ports before nodes, nodes before cables, and the
    /// last drawn of two that overlap.
    pub fn hit(&self, at: At) -> Option<Hit> {
        let socket = self
            .shapes
            .iter()
            .flat_map(Shape::sockets)
            .map(|(socket, middle)| (socket, distance(middle, at)))
            .filter(|(_, distance)| *distance <= PORT_GRAB)
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(socket, _)| Hit::Socket(socket));
        let node = || {
            let shape = self.shapes.iter().rev().find(|shape| shape.contains(at))?;
            Some(Hit::Node(shape.id))
        };
        let wire = || {
            self.wires
                .iter()
                .map(|wire| (wire.ends, wire_distance(&wire.points, at)))
                .filter(|(_, distance)| *distance <= CABLE_GRAB)
                .min_by(|(_, a), (_, b)| a.total_cmp(b))
                .map(|(ends, _)| Hit::Cable(ends))
        };
        socket.or_else(node).or_else(wire)
    }

    /// The cable a drag from `from` makes when dropped at `at`: on a port,
    /// or on a node with a port that takes the signal.
    pub fn drop(&self, from: Socket, at: At) -> Option<CableEnds> {
        let to = match self.hit(at)? {
            Hit::Socket(socket) if socket.output != from.output => socket,
            Hit::Socket(socket) => self.partner(from, socket.node)?,
            Hit::Node(node) => self.partner(from, node)?,
            Hit::Cable(_) => return None,
        };
        let (source, target) = if from.output { (from, to) } else { (to, from) };
        (source.node != target.node)
            .then(|| CableEnds::new(source.node, source.port, target.node, target.port))
    }

    /// The first port of `node` that fits the other end of a cable.
    fn partner(&self, from: Socket, node: NodeId) -> Option<Socket> {
        let shape = self.shape(node)?;
        let ports = if from.output {
            &shape.inputs
        } else {
            &shape.outputs
        };
        let notes = from.port == Port::Notes;
        let port = *ports.iter().find(|port| (**port == Port::Notes) == notes)?;
        Some(Socket {
            node,
            port,
            output: !from.output,
        })
    }
}

/// Points along a cable that leaves `from` to the right and enters `to`
/// from the left.
pub(super) fn curve(from: At, to: At) -> Vec<At> {
    let bend = ((to[0] - from[0]).abs() / 2.0).clamp(CABLE_BEND[0], CABLE_BEND[1]);
    let knots = [from, [from[0] + bend, from[1]], [to[0] - bend, to[1]], to];
    (0..=CABLE_PIECES)
        .map(|step| {
            let t = step as f32 / CABLE_PIECES as f32;
            let rest = 1.0 - t;
            let weights = [
                rest * rest * rest,
                3.0 * rest * rest * t,
                3.0 * rest * t * t,
                t * t * t,
            ];
            [0, 1].map(|axis| {
                knots
                    .iter()
                    .zip(weights)
                    .map(|(knot, weight)| knot[axis] * weight)
                    .sum()
            })
        })
        .collect()
}

/// Whether a node of this kind has an editor to open.
pub(super) fn opens(kind: &NodeKind) -> bool {
    kind.processor().is_some()
}

fn distance(a: At, b: At) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Distance from `at` to the nearest piece of a cable.
fn wire_distance(points: &[At], at: At) -> f32 {
    points
        .windows(2)
        .map(|piece| {
            let ([ax, ay], [bx, by]) = (piece[0], piece[1]);
            let (dx, dy) = (bx - ax, by - ay);
            let length = dx.mul_add(dx, dy * dy).max(f32::EPSILON);
            let along = (((at[0] - ax) * dx + (at[1] - ay) * dy) / length).clamp(0.0, 1.0);
            distance([ax + dx * along, ay + dy * along], at)
        })
        .fold(f32::INFINITY, f32::min)
}
