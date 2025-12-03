use crate::{
    Symbol,
    pix::{
        Node, NodeId, Stream,
        node::{Block, Func, Lit, Module, NodeKind},
    },
};

#[derive(Clone, Copy)]
pub struct VisitContext<'a> {
    pub stream: &'a Stream,
    pub id: NodeId,
    pub node: &'a Node,
}

impl<'a> VisitContext<'a> {
    pub fn new(stream: &'a Stream, id: NodeId) -> Self {
        let node = stream.node(id);
        Self { stream, id, node }
    }
}

pub trait Visitor {
    type Error;
    type Payload;

    fn visit_stream(&mut self, stream: &Stream) -> Result<Self::Payload, Self::Error> {
        let id = stream.root;
        let context = VisitContext::new(stream, id);
        self.visit_node(context)
    }

    fn visit_node(&mut self, context: VisitContext<'_>) -> Result<Self::Payload, Self::Error> {
        match context.node.kind {
            NodeKind::Module(ref module) => self.visit_module(context, module),
            NodeKind::Func(ref func) => self.visit_func(context, func),
            NodeKind::Block(ref block) => self.visit_block(context, block),
            NodeKind::Lit(ref lit) => self.visit_lit(context, lit),
            NodeKind::Builtin(symbol) => self.visit_builtin(context, symbol),
            NodeKind::Call { callee, ref args } => self.visit_call(context, callee, args),
            NodeKind::Ret { block, value } => self.visit_ret(context, block, value),
        }
    }

    fn visit_module(
        &mut self,
        context: VisitContext<'_>,
        module: &Module,
    ) -> Result<Self::Payload, Self::Error>;
    fn visit_func(
        &mut self,
        context: VisitContext<'_>,
        func: &Func,
    ) -> Result<Self::Payload, Self::Error>;
    fn visit_block(
        &mut self,
        context: VisitContext<'_>,
        block: &Block,
    ) -> Result<Self::Payload, Self::Error>;
    fn visit_lit(
        &mut self,
        context: VisitContext<'_>,
        lit: &Lit,
    ) -> Result<Self::Payload, Self::Error>;
    fn visit_builtin(
        &mut self,
        context: VisitContext<'_>,
        symbol: Symbol,
    ) -> Result<Self::Payload, Self::Error>;
    fn visit_call(
        &mut self,
        context: VisitContext<'_>,
        callee: NodeId,
        args: &[NodeId],
    ) -> Result<Self::Payload, Self::Error>;
    fn visit_ret(
        &mut self,
        context: VisitContext<'_>,
        block: NodeId,
        value: Option<NodeId>,
    ) -> Result<Self::Payload, Self::Error>;
}
