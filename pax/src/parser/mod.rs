use tracing::instrument;

use crate::{
    ast::*,
    sources::{SourceId, Span},
    symbols::kw,
    tokens::{Token, TokenCursor, TokenKind},
    ErrorKind, Result, Session, Symbol,
};

pub fn parse(session: &Session, tokens: Vec<Token>, source_id: SourceId) -> Result<Mod> {
    let cursor = TokenCursor::new(tokens, source_id);
    let mut parser = Parser::new(session, cursor);
    parser.parse_program()
}

/// A parser that converts tokens into an AST
pub struct Parser<'a> {
    /// A reference to the active session.
    session: &'a Session,
    /// The tokens being parsed
    tokens: TokenCursor,
}

impl<'a> Parser<'a> {
    /// Create a new parser
    pub fn new(session: &'a Session, tokens: TokenCursor) -> Self {
        Self { session, tokens }
    }

    /// Parse a complete program
    #[instrument(level = "trace", skip(self), err, ret)]
    pub fn parse_program(&mut self) -> Result<Mod> {
        let mut items = Vec::new();
        let start = self.tokens.current().span;

        // Parse items until we hit EOF
        while !self.tokens.eof() {
            items.push(self.parse_item()?);
        }

        // For empty modules (no items parsed), previous() is BOF which is
        // before start (EOF), so use start directly as a zero-length span.
        let span = if items.is_empty() {
            Span::new(start.start, 0)
        } else {
            (start..=self.tokens.previous().span).into()
        };

        Ok(Mod { items, span })
    }

    /// Parse a top-level item
    #[instrument(level = "trace", skip(self), err, ret)]
    fn parse_item(&mut self) -> Result<Item> {
        match self.tokens.current().kind {
            TokenKind::Identifier(kw::Fun) => Ok(Item::Fun(self.parse_function()?)),
            _ => Err(ErrorKind::Parser.with_detail(format!(
                "Expected function definition, got {:?}",
                self.tokens.previous().kind
            ))),
        }
    }

    /// Parse a function definition
    #[instrument(level = "trace", skip(self), err, ret)]
    fn parse_function(&mut self) -> Result<FunDef> {
        let start = self.tokens.current().span;
        self.tokens.advance();

        // Parse function name
        let name = self.parse_name()?.name;

        // Parse parameter list
        self.tokens
            .consume(TokenKind::OpenParen, "Expected '(' after function name")?;
        self.tokens
            .consume(TokenKind::CloseParen, "Expected ')' after parameter list")?;

        // Parse function body
        let body = self.parse_block()?;

        let end = body.span;
        Ok(FunDef {
            name,
            body,
            span: (start..=end).into(),
        })
    }

    /// Parse a block of statements
    #[instrument(level = "trace", skip(self), err, ret)]
    fn parse_block(&mut self) -> Result<BlockStmt> {
        let start = self.tokens.previous().span;
        self.tokens
            .consume(TokenKind::OpenBrace, "Expected '{' before function body")?;

        let mut statements = Vec::new();

        while !self.tokens.check(TokenKind::CloseBrace) && !self.tokens.eof() {
            statements.push(self.parse_statement()?);
        }

        self.tokens
            .consume(TokenKind::CloseBrace, "Expected '}' after block")?;

        Ok(BlockStmt {
            statements,
            span: (start..=self.tokens.previous().span()).into(),
        })
    }

    /// Parse a statement
    #[instrument(level = "trace", skip(self), err, ret)]
    fn parse_statement(&mut self) -> Result<Stmt> {
        let stmt = match self.tokens.current().kind {
            TokenKind::Identifier(_) => {
                // This is a function call
                let expr = self.parse_call()?;
                Stmt::Expr(ExprStmt {
                    expr,
                    span: self.tokens.previous().span,
                })
            }
            _ => {
                return Err(ErrorKind::Parser.with_detail(format!(
                    "Expected statement, got {:?}",
                    self.tokens.previous().kind
                )));
            }
        };

        // Require semicolon after statement
        self.tokens
            .consume(TokenKind::Semicolon, "Expected ';' after statement")?;

        Ok(stmt)
    }

    /// Parse a function call
    #[instrument(level = "trace", skip(self), err, ret)]
    fn parse_call(&mut self) -> Result<Expr> {
        let name = self.parse_name()?;
        let start = name.span;
        let callee = Box::new(Expr::Name(name));

        self.tokens
            .consume(TokenKind::OpenParen, "Expected '(' after function name")?;

        let mut arguments = Vec::new();
        if !self.tokens.check(TokenKind::CloseParen) {
            loop {
                arguments.push(self.parse_expression()?);
                if !self.tokens.consume_if_matches(TokenKind::Comma)? {
                    break;
                }
            }
        }

        let rparen = self
            .tokens
            .consume(TokenKind::CloseParen, "Expected ')' after arguments")?;

        Ok(Expr::Call(CallExpr {
            callee,
            arguments,
            span: (start..=rparen.span()).into(),
        }))
    }

    #[instrument(level = "trace", skip(self), err, ret)]
    fn parse_name(&mut self) -> Result<Name> {
        match self.tokens.current().kind {
            TokenKind::Identifier(sym) => {
                let span = self.tokens.current().span;
                self.tokens.advance();
                Ok(Name { name: sym, span })
            }
            _ => Err(ErrorKind::Parser.with_detail(format!(
                "Expected identifier, got {:?}",
                self.tokens.previous().kind
            ))),
        }
    }

    /// Parse an expression
    #[instrument(level = "trace", skip(self), err, ret)]
    fn parse_expression(&mut self) -> Result<Expr> {
        match &self.tokens.current().kind {
            TokenKind::String => {
                let span = self.tokens.current().span;
                let text = self.session.sources().text(span);
                let sym = Symbol::intern(text);
                self.tokens.advance();
                Ok(Expr::Lit(LitExpr {
                    value: Lit::Str(sym),
                    span,
                }))
            }
            _ => Err(ErrorKind::Parser.with_detail(format!(
                "Expected expression, got {:?}",
                self.tokens.previous().kind
            ))),
        }
    }
}
