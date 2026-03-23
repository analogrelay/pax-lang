use tracing::instrument;

use crate::{
    ast::*,
    sources::{SourceId, Span},
    symbols::{kw, ty},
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

        let mut params = Vec::new();
        if !self.tokens.check(TokenKind::CloseParen) {
            loop {
                params.push(self.parse_param()?);
                if !self.tokens.consume_if_matches(TokenKind::Comma)? {
                    break;
                }
            }
        }

        self.tokens
            .consume(TokenKind::CloseParen, "Expected ')' after parameter list")?;

        // Parse optional return type annotation
        let ret_ty = if self.tokens.consume_if_matches(TokenKind::Colon)? {
            Some(self.parse_type()?)
        } else {
            None
        };

        // Parse function body
        let body = self.parse_block()?;

        let end = body.span;
        Ok(FunDef {
            name,
            params,
            ret_ty,
            body,
            span: (start..=end).into(),
        })
    }

    /// Parse a function parameter: `name: type`
    #[instrument(level = "trace", skip(self), err, ret)]
    fn parse_param(&mut self) -> Result<Param> {
        let name_node = self.parse_name()?;
        let start = name_node.span;

        self.tokens
            .consume(TokenKind::Colon, "Expected ':' after parameter name")?;

        let ty = self.parse_type()?;
        let end = ty.span();

        Ok(Param {
            name: name_node.name,
            ty,
            span: (start..=end).into(),
        })
    }

    /// Parse a type expression
    #[instrument(level = "trace", skip(self), err, ret)]
    fn parse_type(&mut self) -> Result<TypeExpr> {
        // Check for pointer types: *T or *mut T
        if self.tokens.check(TokenKind::Star) {
            let star_span = self.tokens.current().span;
            self.tokens.advance();

            // Check for *mut T
            if self.tokens.check(TokenKind::Identifier(kw::Mut)) {
                self.tokens.advance();
                let pointee = self.parse_type()?;
                let span = (star_span..=pointee.span()).into();
                return Ok(TypeExpr::PtrMut(Box::new(pointee), span));
            }

            // Otherwise it's *T (immutable pointer)
            let pointee = self.parse_type()?;
            let span = (star_span..=pointee.span()).into();
            return Ok(TypeExpr::Ptr(Box::new(pointee), span));
        }

        // Parse primitive type names
        if let Some(sym) = self.tokens.identifier_symbol() {
            let span = self.tokens.current().span;
            let kind = match sym {
                s if s == ty::U8 => PrimitiveKind::U8,
                s if s == ty::U16 => PrimitiveKind::U16,
                s if s == ty::U32 => PrimitiveKind::U32,
                s if s == ty::U64 => PrimitiveKind::U64,
                s if s == ty::I8 => PrimitiveKind::I8,
                s if s == ty::I16 => PrimitiveKind::I16,
                s if s == ty::I32 => PrimitiveKind::I32,
                s if s == ty::I64 => PrimitiveKind::I64,
                s if s == ty::F32 => PrimitiveKind::F32,
                s if s == ty::F64 => PrimitiveKind::F64,
                s if s == ty::Bool => PrimitiveKind::Bool,
                _ => {
                    let slice = self.session.sources().text(span);
                    let text: &str = slice.as_ref();
                    return Err(ErrorKind::Parser.with_detail(format!("Unknown type '{}'", text)));
                }
            };
            self.tokens.advance();
            return Ok(TypeExpr::Primitive(PrimitiveType { kind, span }));
        }

        Err(ErrorKind::Parser.with_detail(format!(
            "Expected type, got {:?}",
            self.tokens.current().kind
        )))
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
        // Check for let statement
        if self.tokens.check(TokenKind::Identifier(kw::Let)) {
            return self.parse_let();
        }

        // Parse a general expression statement
        let expr = self.parse_expression()?;
        let span = self.tokens.previous().span;

        let stmt = Stmt::Expr(ExprStmt { expr, span });

        // Require semicolon after statement
        self.tokens
            .consume(TokenKind::Semicolon, "Expected ';' after statement")?;

        Ok(stmt)
    }

    /// Parse a let binding: `let name: type = expr;`
    #[instrument(level = "trace", skip(self), err, ret)]
    fn parse_let(&mut self) -> Result<Stmt> {
        let start = self.tokens.current().span;
        self.tokens.advance(); // consume 'let'

        // Parse variable name
        let name = self.parse_name()?.name;

        // Parse type annotation
        self.tokens.consume(
            TokenKind::Colon,
            "Expected ':' after variable name in let binding",
        )?;
        let ty = self.parse_type()?;

        // Parse initializer
        self.tokens
            .consume(TokenKind::Assign, "Expected '=' after type in let binding")?;
        let init = self.parse_expression()?;

        // Require semicolon
        let semi = self
            .tokens
            .consume(TokenKind::Semicolon, "Expected ';' after let statement")?;

        Ok(Stmt::Let(LetStmt {
            name,
            ty,
            init,
            span: (start..=semi.span()).into(),
        }))
    }

    /// Parse a function call given an already-parsed callee name.
    /// Expects the cursor to be on `(`.
    #[instrument(level = "trace", skip(self), err, ret)]
    fn parse_call_with_callee(&mut self, name: Name) -> Result<Expr> {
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

    /// Parse an expression, starting with the primary (atom) and then handling
    /// binary operators at the same precedence level (no precedence climbing yet).
    #[instrument(level = "trace", skip(self), err, ret)]
    fn parse_expression(&mut self) -> Result<Expr> {
        let mut left = self.parse_primary()?;

        // Parse binary operators (flat, no precedence for now)
        while let Some(op) = self.try_bin_op() {
            let right = self.parse_primary()?;
            let span = (left.span()..=right.span()).into();
            left = Expr::Bin(BinExpr {
                left: Box::new(left),
                operator: op,
                right: Box::new(right),
                span,
            });
        }

        Ok(left)
    }

    /// Try to consume a binary operator token and return the corresponding `BinOp`.
    fn try_bin_op(&mut self) -> Option<BinOp> {
        let op = match self.tokens.current().kind {
            TokenKind::Plus => BinOp::Add,
            TokenKind::Minus => BinOp::Subtract,
            TokenKind::Star => BinOp::Multiply,
            TokenKind::Slash => BinOp::Divide,
            TokenKind::Equals => BinOp::Equals,
            _ => return None,
        };
        self.tokens.advance();
        Some(op)
    }

    /// Parse a primary expression (atom): literal, name, unary, or call.
    #[instrument(level = "trace", skip(self), err, ret)]
    fn parse_primary(&mut self) -> Result<Expr> {
        // Unary negation operator
        if self.tokens.check(TokenKind::Minus) {
            let span_start = self.tokens.current().span;
            self.tokens.advance();
            let operand = self.parse_primary()?;
            let span = (span_start..=operand.span()).into();
            return Ok(Expr::Unary(UnExpr {
                operator: UnOp::Negate,
                operand: Box::new(operand),
                span,
            }));
        }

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
            TokenKind::Integer => {
                let span = self.tokens.current().span;
                let slice = self.session.sources().text(span);
                let text: &str = slice.as_ref();
                let value: i64 = text.parse().map_err(|_| {
                    ErrorKind::Parser.with_detail(format!("Invalid integer literal: {}", text))
                })?;
                self.tokens.advance();
                Ok(Expr::Lit(LitExpr {
                    value: Lit::Int(value),
                    span,
                }))
            }
            TokenKind::Float => {
                let span = self.tokens.current().span;
                let slice = self.session.sources().text(span);
                let text: &str = slice.as_ref();
                let value: f64 = text.parse().map_err(|_| {
                    ErrorKind::Parser.with_detail(format!("Invalid float literal: {}", text))
                })?;
                self.tokens.advance();
                Ok(Expr::Lit(LitExpr {
                    value: Lit::Float(value),
                    span,
                }))
            }
            TokenKind::Identifier(_) => {
                let name = self.parse_name()?;
                // Check if this is a function call (name followed by open paren)
                if self.tokens.check(TokenKind::OpenParen) {
                    self.parse_call_with_callee(name)
                } else {
                    // Just a name reference
                    Ok(Expr::Name(name))
                }
            }
            _ => Err(ErrorKind::Parser.with_detail(format!(
                "Expected expression, got {:?}",
                self.tokens.current().kind
            ))),
        }
    }
}
