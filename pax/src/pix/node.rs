use std::{num::NonZeroUsize, ops::Range};

use crate::{Symbol, pix::Stream};

pub struct Node {
    pub kind: NodeKind,
}

impl Node {
    pub fn new(kind: NodeKind) -> Self {
        Self { kind }
    }
}

impl std::fmt::Display for Node {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "<node>")
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NodeId(pub NonZeroUsize);

impl std::fmt::Display for NodeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "%{}", self.0)
    }
}

pub enum NodeKind {
    Module(Module),
    Func(Func),
    Block(Block),
    Lit(Lit),
    Builtin(Symbol),
    Call {
        callee: NodeId,
        args: Vec<NodeId>,
    },
    Ret {
        block: NodeId,
        value: Option<NodeId>,
    },
}

impl From<NodeKind> for Node {
    fn from(kind: NodeKind) -> Self {
        Node::new(kind)
    }
}

pub enum Ref {
    Node(NodeId),
}

pub struct Module {
    pub members: Vec<Member>,
}

impl From<Module> for Node {
    fn from(module: Module) -> Self {
        Node::new(NodeKind::Module(module))
    }
}
pub struct Member {
    pub name: Symbol,
    pub body: NodeId,
}

pub struct Func {
    pub body: NodeId,
}

impl From<Func> for Node {
    fn from(func: Func) -> Self {
        Node::new(NodeKind::Func(func))
    }
}

pub struct Block {
    pub nodes: Range<NodeId>,
}

impl From<Block> for Node {
    fn from(block: Block) -> Self {
        Node::new(NodeKind::Block(block))
    }
}

pub enum Lit {
    Int(i64),
    Float(f64),
    Str(Symbol),
}

impl From<Lit> for Node {
    fn from(lit: Lit) -> Self {
        Node::new(NodeKind::Lit(lit))
    }
}
