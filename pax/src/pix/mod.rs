mod fmt;
mod node;
mod visitor;

use std::{collections::HashSet, num::NonZeroUsize};

use crate::{
    Result, Symbol, SymbolTable, ast,
    pix::node::{Block, Func, Lit, Member, NodeKind},
};
pub use node::{Node, NodeId};
pub use visitor::Visitor;

pub struct Stream {
    pub symbols: Vec<Symbol>,
    pub nodes: Vec<Node>,
    pub root: NodeId,
}

impl Stream {
    pub fn generate(ast: &ast::Module) -> Result<Self> {
        let mut generator = Generator::new();
        let root = generator.generate_module(ast)?;
        Ok(Self {
            symbols: generator.symbols.into_iter().collect(),
            nodes: generator.nodes,
            root,
        })
    }

    pub fn node(&self, id: NodeId) -> &Node {
        let idx = id.0.get() - 1;
        assert!(idx < self.nodes.len(), "Node ID out of bounds: {}", id.0);
        &self.nodes[idx]
    }

    pub fn format<'a>(&'a self, symbols: &'a SymbolTable) -> FormattableStream<'a> {
        FormattableStream::new(self, symbols)
    }
}

pub struct FormattableStream<'a> {
    stream: &'a Stream,
    symbols: &'a SymbolTable,
}

impl<'a> FormattableStream<'a> {
    pub fn new(stream: &'a Stream, symbols: &'a SymbolTable) -> Self {
        Self { stream, symbols }
    }
}

impl std::fmt::Display for FormattableStream<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut visitor = fmt::DisplayVisitor::new(self.stream, self.symbols, f);
        visitor.visit_stream(self.stream)
    }
}

struct Generator {
    symbols: HashSet<Symbol>,
    nodes: Vec<Node>,
}

impl Generator {
    pub fn new() -> Self {
        Self {
            symbols: HashSet::new(),
            nodes: Vec::new(),
        }
    }

    fn next_id(&self) -> NodeId {
        NodeId(NonZeroUsize::new(self.nodes.len() + 1).unwrap())
    }

    fn emit(&mut self, node: impl Into<Node>) -> NodeId {
        let idx = self.next_id();
        let node = node.into();
        self.nodes.push(node);
        idx
    }

    fn capture(&mut self, symbol: Symbol) {
        self.symbols.insert(symbol);
    }

    fn generate_module(&mut self, ast: &ast::Module) -> Result<NodeId> {
        let members = ast
            .items
            .iter()
            .map(|item| match item {
                ast::Item::Function(func) => self.generate_function(func),
            })
            .collect::<Result<Vec<_>>>()?;
        let module = node::Module { members };
        Ok(self.emit(module))
    }

    fn generate_function(&mut self, func: &ast::FunctionDef) -> Result<Member> {
        let body = self.generate_block(&func.body)?;
        let name = func.name;
        let func = self.emit(Func { body: body.into() });
        Ok(Member {
            name,
            body: func.into(),
        })
    }

    fn generate_block(&mut self, body: &ast::BlockStmt) -> Result<NodeId> {
        let start = self.next_id();
        for stmt in &body.statements {
            self.generate_stmt(stmt)?;
        }
        let end = self.next_id();
        Ok(self.emit(Block { nodes: start..end }))
    }

    fn generate_stmt(&mut self, stmt: &ast::Stmt) -> Result<()> {
        match stmt {
            ast::Stmt::Expr(expr_stmt) => self.generate_expr(&expr_stmt.expr)?,
            ast::Stmt::Block(_) => todo!(),
        };
        Ok(())
    }

    fn generate_expr(&mut self, expr: &ast::Expr) -> Result<NodeId> {
        todo!()
    }
}
