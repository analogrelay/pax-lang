use crate::{
    sources::{Loc, SourceId, Span},
    tokens::{text::TextCursor, Token, TokenKind},
    Session, Symbol,
};

/// A tokenizer that converts source text into a sequence of tokens
pub struct Tokenizer<'a> {
    /// The current parsing session
    session: &'a Session,
    /// The cursor over the source text
    cursor: TextCursor<'a>,
}

impl<'a> Tokenizer<'a> {
    /// Create a new tokenizer for the given source text
    pub fn new(session: &'a Session, source: &'a str, source_id: SourceId) -> Self {
        let start = Loc::start_of(source_id);
        let cursor = TextCursor::new(source, start);
        Self { session, cursor }
    }

    /// Get the current position in the source
    pub fn pos(&self) -> Loc {
        self.cursor.pos()
    }

    /// Get the source text being tokenized
    pub fn source(&self) -> &str {
        self.cursor.source()
    }

    /// Skip any whitespace characters and return the next non-whitespace character
    fn skip_whitespace(&mut self) {
        while let Some(c) = self.cursor.peek() {
            if !c.is_whitespace() {
                break;
            }
            self.cursor.next();
        }
    }

    /// Get the next token from the source
    pub fn next_token(&mut self) -> Token {
        // Skip whitespace
        self.skip_whitespace();

        // Check if we're at the end
        if self.cursor.is_eof() {
            return Token::new(TokenKind::Eof, Span::new(self.cursor.pos(), 0));
        }

        let c = self.cursor.peek().unwrap();

        if c.is_alphabetic() || c == '_' || c == '@' {
            self.cursor.next(); // consume the character
            self.consume_identifier()
        } else if c == '"' {
            self.cursor.next(); // consume the character
            self.consume_string()
        } else if c.is_ascii_digit() {
            self.consume_number()
        } else if c == '-' {
            // Look ahead to see if this is -> (arrow)
            let next_char = self.cursor.source()[self.cursor.pos().offset + 1..]
                .chars()
                .next();
            if next_char == Some('>') {
                let start = self.cursor.pos();
                self.cursor.next(); // consume '-'
                self.cursor.next(); // consume '>'
                Token::new(TokenKind::Arrow, Span::new(start, 2))
            } else {
                // Look ahead to see if this is a negative number
                let next_is_digit = next_char.map_or(false, |next| next.is_ascii_digit());
                if next_is_digit {
                    self.consume_number()
                } else {
                    self.cursor.next(); // consume the minus
                    Token::new(TokenKind::Minus, Span::new(self.cursor.pos().add(-1), 1))
                }
            }
        } else if let Some(op) = self.try_operator() {
            op
        } else {
            // Skip invalid characters
            self.cursor.next();
            self.next_token()
        }
    }

    /// Try to consume an operator token
    fn try_operator(&mut self) -> Option<Token> {
        let start = self.cursor.pos();
        let c = self.cursor.next()?;

        match c {
            '+' => Some(Token::new(TokenKind::Plus, Span::new(start, 1))),
            '-' => Some(Token::new(TokenKind::Minus, Span::new(start, 1))),
            '*' => Some(Token::new(TokenKind::Star, Span::new(start, 1))),
            '/' => Some(Token::new(TokenKind::Slash, Span::new(start, 1))),
            '=' => {
                if let Some('=') = self.cursor.peek() {
                    self.cursor.next();
                    Some(Token::new(TokenKind::Equals, Span::new(start, 2)))
                } else {
                    Some(Token::new(TokenKind::Assign, Span::new(start, 2)))
                }
            }
            '(' => Some(Token::new(TokenKind::OpenParen, Span::new(start, 1))),
            ')' => Some(Token::new(TokenKind::CloseParen, Span::new(start, 1))),
            '[' => Some(Token::new(TokenKind::OpenBracket, Span::new(start, 1))),
            ']' => Some(Token::new(TokenKind::CloseBracket, Span::new(start, 1))),
            '{' => Some(Token::new(TokenKind::OpenBrace, Span::new(start, 1))),
            '}' => Some(Token::new(TokenKind::CloseBrace, Span::new(start, 1))),
            ',' => Some(Token::new(TokenKind::Comma, Span::new(start, 1))),
            ':' => Some(Token::new(TokenKind::Colon, Span::new(start, 1))),
            ';' => Some(Token::new(TokenKind::Semicolon, Span::new(start, 1))),
            _ => None,
        }
    }

    /// Consume an identifier or keyword
    fn consume_identifier(&mut self) -> Token {
        // -1 because we already consumed the first char
        let start = self.cursor.pos().add(-1);

        // Consume the rest of the identifier
        let len = self
            .cursor
            .consume_while(|c| c.is_alphanumeric() || c == '_');
        let total_len = len + 1; // +1 for the first char we consumed

        // Check if this is a keyword
        let text = &self.cursor.source()[start.offset..start.offset + total_len];
        let symbol = Symbol::intern(text);
        Token::new(TokenKind::Identifier(symbol), Span::new(start, total_len))
    }

    /// Consume a string literal
    fn consume_string(&mut self) -> Token {
        // -1 because we already consumed the opening quote
        let start = self.cursor.pos().add(-1);

        // Consume until we find the closing quote or end of input
        let mut len = 0;
        while let Some(c) = self.cursor.next() {
            if c == '"' {
                // +2 for the quotes
                return Token::new(TokenKind::String, Span::new(start, len + 2));
            }
            len += 1;
        }

        // If we get here, we hit EOF without finding a closing quote
        // Just return what we have as a string token
        // +1 for the opening quote
        Token::new(TokenKind::String, Span::new(start, len + 1))
    }

    /// Consume a number literal
    fn consume_number(&mut self) -> Token {
        let start = self.cursor.pos();
        let mut len = 0;

        // Consume the integer part
        len += self.cursor.consume_while(|c| c.is_ascii_digit());

        // Check for decimal point
        if let Some('.') = self.cursor.peek() {
            self.cursor.next();
            len += 1;

            // Consume the fractional part
            len += self.cursor.consume_while(|c| c.is_ascii_digit());

            // Check for exponent
            if let Some('e' | 'E') = self.cursor.peek() {
                self.cursor.next();
                len += 1;

                // Check for sign
                if let Some('+' | '-') = self.cursor.peek() {
                    self.cursor.next();
                    len += 1;
                }

                // Consume the exponent
                len += self.cursor.consume_while(|c| c.is_ascii_digit());
            }

            Token::new(TokenKind::Float, Span::new(start, len))
        } else {
            Token::new(TokenKind::Integer, Span::new(start, len))
        }
    }

    /// Tokenize the entire source text
    pub fn tokenize(mut self) -> Vec<Token> {
        let mut tokens = Vec::new();
        loop {
            let token = self.next_token();
            tokens.push(token.clone());
            if token.kind == TokenKind::Eof {
                break;
            }
        }
        tokens
    }

    pub fn text(&self, span: Span) -> &str {
        &self.cursor.source()[span.start.offset..span.end().offset]
    }
}

#[cfg(test)]
mod tests {
    use crate::{symbols::kw, Session, Symbol};
    use pax_macros::session_test;

    use super::*;

    fn tokenize_and_validate(session: &Session, input: &str) -> Vec<TokenKind> {
        let root = session
            .sources()
            .add_source("test".to_string(), input.to_string());
        let source_file = session.sources().get(root);
        let tokenizer = Tokenizer::new(session, source_file.content.as_str(), root);
        let tokens = tokenizer.tokenize();

        // Validate that spans are sequential with no gaps (except for whitespace)
        let mut last_end = 0;
        for (i, token) in tokens.iter().enumerate() {
            let start = token.span.start.offset;

            // Check that there are no gaps (only whitespace allowed between tokens)
            if start > last_end {
                let gap = &input[last_end..start];
                assert!(
                    gap.chars().all(|c| c.is_whitespace()),
                    "Token {} has non-whitespace gap before it: {:?}",
                    i,
                    gap
                );
            }

            assert!(
                start >= last_end,
                "Token {} at offset {} starts before previous token end {}",
                i,
                start,
                last_end
            );
            last_end = token.span.end().offset;
        }

        // Validate that the token stream covers the entire input (excluding trailing whitespace)
        let trimmed_len = input.trim_end().len();
        assert!(
            last_end >= trimmed_len,
            "Token stream ends at {} but input (trimmed) has length {}",
            last_end,
            trimmed_len
        );

        tokens.into_iter().map(|t| t.kind).collect()
    }

    #[session_test]
    fn identifier(session: Session) {
        let tokens = tokenize_and_validate(&session, "hello");
        assert_eq!(
            tokens,
            vec![
                TokenKind::Identifier(Symbol::intern("hello")),
                TokenKind::Eof,
            ]
        );
    }

    #[session_test]
    fn keyword(session: Session) {
        let tokens = tokenize_and_validate(&session, "fun");
        assert_eq!(
            tokens,
            vec![TokenKind::Identifier(kw::Fun), TokenKind::Eof,]
        );
    }

    #[session_test]
    fn mixed(session: Session) {
        let tokens = tokenize_and_validate(&session, "fun hello");
        assert_eq!(
            tokens,
            vec![
                TokenKind::Identifier(kw::Fun),
                TokenKind::Identifier(Symbol::intern("hello")),
                TokenKind::Eof,
            ]
        );
    }

    #[session_test]
    fn operators(session: Session) {
        let tokens = tokenize_and_validate(&session, "+ - * / = == ");
        assert_eq!(
            tokens,
            vec![
                TokenKind::Plus,
                TokenKind::Minus,
                TokenKind::Star,
                TokenKind::Slash,
                TokenKind::Assign,
                TokenKind::Equals,
                TokenKind::Eof,
            ]
        );
    }

    #[session_test]
    fn grouping(session: Session) {
        let tokens = tokenize_and_validate(&session, "()[]{}");
        assert_eq!(
            tokens,
            vec![
                TokenKind::OpenParen,
                TokenKind::CloseParen,
                TokenKind::OpenBracket,
                TokenKind::CloseBracket,
                TokenKind::OpenBrace,
                TokenKind::CloseBrace,
                TokenKind::Eof,
            ]
        );
    }

    #[session_test]
    fn assignment(session: Session) {
        let tokens = tokenize_and_validate(&session, "let x = 42");
        assert_eq!(
            tokens,
            vec![
                TokenKind::Identifier(kw::Let),
                TokenKind::Identifier(Symbol::intern("x")),
                TokenKind::Assign,
                TokenKind::Integer,
                TokenKind::Eof,
            ]
        );
    }

    #[session_test]
    fn function_def(session: Session) {
        let tokens = tokenize_and_validate(&session, "fun main() { }");
        assert_eq!(
            tokens,
            vec![
                TokenKind::Identifier(kw::Fun),
                TokenKind::Identifier(Symbol::intern("main")),
                TokenKind::OpenParen,
                TokenKind::CloseParen,
                TokenKind::OpenBrace,
                TokenKind::CloseBrace,
                TokenKind::Eof,
            ]
        );
    }

    #[session_test]
    fn empty(session: Session) {
        let tokens = tokenize_and_validate(&session, "");
        assert_eq!(tokens, vec![TokenKind::Eof]);
    }
}
