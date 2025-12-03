use crate::{
    Result, SymbolTable, Token, TokenKind, Tokenizer,
    ast::*,
    sources::{Loc, Span},
    tokenizer::Keyword,
};
use std::mem;

pub fn parse(source: &str, start: Loc, symbol_table: &mut SymbolTable) -> Result<Module> {
    let mut tokenizer = Tokenizer::new(source, start);
    let mut parser = Parser::new(&mut tokenizer, symbol_table);
    parser.parse_program()
}

/// A parser that converts tokens into an AST
pub struct Parser<'a> {
    /// The tokenizer providing tokens
    tokenizer: &'a mut Tokenizer<'a>,
    /// The symbol table used for identifiers, and literals
    symbols: &'a mut SymbolTable,
    /// The current token being processed
    current: Token,
    /// The previous token that was processed
    previous: Token,
}

impl<'a> Parser<'a> {
    /// Create a new parser
    pub fn new(tokenizer: &'a mut Tokenizer<'a>, symbols: &'a mut SymbolTable) -> Self {
        let start = tokenizer.pos();
        Self {
            tokenizer,
            symbols,
            current: Token::new(TokenKind::Eof, Span::new(start, 0)),
            previous: Token::new(TokenKind::Eof, Span::new(start, 0)),
        }
    }

    /// Parse a complete program
    pub fn parse_program(&mut self) -> Result<Module> {
        let mut items = Vec::new();
        let start = self.current.span;

        // Advance to the first token
        self.advance()?;

        // Parse items until we hit EOF
        while !self.is_at_end() {
            items.push(self.parse_item()?);
        }

        Ok(Module {
            items,
            span: (start..=self.previous.span).into(),
        })
    }

    /// Parse a top-level item
    fn parse_item(&mut self) -> Result<Item> {
        match self.current.kind {
            TokenKind::Keyword(Keyword::Fun) => Ok(Item::Function(self.parse_function()?)),
            _ => Err(crate::Error::ParseError(format!(
                "Expected function definition, got {:?}",
                self.previous.kind
            ))),
        }
    }

    /// Parse a function definition
    fn parse_function(&mut self) -> Result<FunctionDef> {
        let start = self.current.span;
        self.advance()?;

        // Parse function name
        let name = self.parse_name()?.name;

        // Parse parameter list
        self.consume(TokenKind::OpenParen, "Expected '(' after function name")?;
        self.consume(TokenKind::CloseParen, "Expected ')' after parameter list")?;

        // Parse function body
        let body = self.parse_block()?;

        let end = body.span;
        Ok(FunctionDef {
            name,
            body,
            span: (start..=end).into(),
        })
    }

    /// Parse a block of statements
    fn parse_block(&mut self) -> Result<BlockStmt> {
        let start = self.previous.span;
        self.consume(TokenKind::OpenBrace, "Expected '{' before function body")?;

        let mut statements = Vec::new();

        while !self.check(TokenKind::CloseBrace) && !self.is_at_end() {
            statements.push(self.parse_statement()?);
        }

        self.consume(TokenKind::CloseBrace, "Expected '}' after block")?;

        Ok(BlockStmt {
            statements,
            span: (start..=self.previous.span()).into(),
        })
    }

    /// Parse a statement
    fn parse_statement(&mut self) -> Result<Stmt> {
        let stmt = match self.current.kind {
            TokenKind::Identifier => {
                // This is a function call
                let expr = self.parse_call()?;
                Stmt::Expr(ExprStmt {
                    expr,
                    span: self.previous.span,
                })
            }
            _ => {
                return Err(crate::Error::ParseError(format!(
                    "Expected statement, got {:?}",
                    self.previous.kind
                )));
            }
        };

        // Require semicolon after statement
        self.consume(TokenKind::Semicolon, "Expected ';' after statement")?;

        Ok(stmt)
    }

    /// Parse a function call
    fn parse_call(&mut self) -> Result<Expr> {
        let name = self.parse_name()?;
        let start = name.span;
        let callee = Box::new(Expr::Name(name));

        self.consume(TokenKind::OpenParen, "Expected '(' after function name")?;

        let mut arguments = Vec::new();
        if !self.check(TokenKind::CloseParen) {
            loop {
                arguments.push(self.parse_expression()?);
                if !self.match_token(TokenKind::Comma)? {
                    break;
                }
            }
        }

        let rparen = self.consume(TokenKind::CloseParen, "Expected ')' after arguments")?;

        Ok(Expr::Call(CallExpr {
            callee,
            arguments,
            span: (start..=rparen.span()).into(),
        }))
    }

    fn parse_name(&mut self) -> Result<Name> {
        match &self.current.kind {
            TokenKind::Identifier => {
                let span = self.current.span;
                let text = self.tokenizer.text(span);
                let sym = self.symbols.intern(text);
                self.advance()?;
                Ok(Name { name: sym, span })
            }
            _ => Err(crate::Error::ParseError(format!(
                "Expected identifier, got {:?}",
                self.previous.kind
            ))),
        }
    }

    /// Parse an expression
    fn parse_expression(&mut self) -> Result<Expr> {
        match &self.current.kind {
            TokenKind::String => {
                let span = self.current.span;
                let text = self.tokenizer.text(span);
                let sym = self.symbols.intern(&text[1..text.len() - 1]);
                self.advance()?;
                Ok(Expr::Literal(Literal {
                    value: LiteralValue::String(sym),
                    span,
                }))
            }
            _ => Err(crate::Error::ParseError(format!(
                "Expected expression, got {:?}",
                self.previous.kind
            ))),
        }
    }

    /// Consume a token of the expected kind, returning an error if it doesn't match
    fn consume(&mut self, kind: TokenKind, error_msg: &str) -> Result<&Token> {
        if self.check(kind) {
            self.advance()?;
            Ok(&self.previous)
        } else {
            Err(crate::Error::ParseError(format!(
                "{} (got {:?})",
                error_msg, self.current.kind
            )))
        }
    }

    /// Check if the current token matches the given kind
    fn check(&self, kind: TokenKind) -> bool {
        self.current.kind == kind
    }

    /// Check if we're at the end of the input
    fn is_at_end(&self) -> bool {
        matches!(self.current.kind, TokenKind::Eof)
    }

    /// Advance to the next token
    fn advance(&mut self) -> Result<()> {
        mem::swap(&mut self.previous, &mut self.current);
        self.current = self.tokenizer.next_token();
        Ok(())
    }

    /// Try to match the current token against the given kind
    fn match_token(&mut self, kind: TokenKind) -> Result<bool> {
        if self.check(kind) {
            self.advance()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }
}
