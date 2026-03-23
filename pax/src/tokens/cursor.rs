use tracing::trace;

use crate::{
    sources::{Loc, SourceId, Span},
    tokens::{Token, TokenKind},
    ErrorKind,
};

pub struct TokenCursor {
    stream: Vec<Token>,
    position: usize,
    source_id: SourceId,
}

impl TokenCursor {
    pub fn new(stream: Vec<Token>, source_id: SourceId) -> Self {
        trace!(start = ?stream.first().map(|t| &t.kind), "creating TokenCursor");
        Self {
            stream,
            position: 0,
            source_id,
        }
    }

    pub fn current(&self) -> Token {
        self.stream.get(self.position).cloned().unwrap_or_else(|| {
            let end_loc = Loc {
                source: self.source_id,
                offset: self.stream.last().map_or(0, |t| t.span.end().offset),
            };
            Token {
                kind: TokenKind::Eof,
                span: Span::new(end_loc, 0),
            }
        })
    }

    pub fn advance(&mut self) {
        if self.position < self.stream.len() {
            let token = &self.stream[self.position];
            self.position += 1;
            trace!(past = ?token.kind, to = ?self.current().kind, position = self.position, "advance");
        }
    }

    pub fn previous(&self) -> Token {
        if self.position == 0 {
            let start_loc = Loc {
                source: self.source_id,
                offset: 0,
            };
            Token {
                kind: TokenKind::Bof,
                span: Span::new(start_loc, 0),
            }
        } else {
            self.stream[self.position - 1].clone()
        }
    }

    /// Try to match the current token against the given kind
    pub fn consume_if_matches(&mut self, kind: TokenKind) -> crate::Result<bool> {
        let matched = self.check(kind);
        if matched {
            self.advance();
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Check if the current token matches the given kind
    pub fn check(&self, kind: TokenKind) -> bool {
        trace!(expected = ?kind, actual = ?self.current().kind, "checking");
        self.current().kind == kind
    }

    /// Check if the current token is any identifier (regardless of symbol value)
    pub fn check_identifier(&self) -> bool {
        matches!(self.current().kind, TokenKind::Identifier(_))
    }

    /// Get the symbol of the current token if it's an identifier
    pub fn identifier_symbol(&self) -> Option<crate::Symbol> {
        match self.current().kind {
            TokenKind::Identifier(sym) => Some(sym),
            _ => None,
        }
    }

    /// Check if we're at the end of the input
    pub fn eof(&self) -> bool {
        matches!(self.current().kind, TokenKind::Eof)
    }

    /// Consume a token of the expected kind, returning an error if it doesn't match
    pub fn consume(&mut self, kind: TokenKind, error_msg: &str) -> crate::Result<Token> {
        if self.check(kind) {
            self.advance();
            Ok(self.previous())
        } else {
            let actual = self.current().kind;
            trace!(expected = ?kind, actual = ?actual, "consume failed");
            Err(ErrorKind::Parser.with_detail(format!("{} (got {:?})", error_msg, actual)))
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Session, Symbol};
    use pax_macros::session_test;

    use super::*;

    /// Helper to create a TokenCursor from a token stream for testing
    fn make_cursor(session: &Session, tokens: Vec<TokenKind>) -> TokenCursor {
        let source_id = session
            .sources()
            .add_source("test".to_string(), "test source".to_string());

        let mut offset = 0;
        let token_stream: Vec<Token> = tokens
            .into_iter()
            .map(|kind| {
                let loc = Loc {
                    source: source_id,
                    offset,
                };
                let len = 1; // Simple fixed length for testing
                offset += len;
                Token {
                    kind,
                    span: Span::new(loc, len),
                }
            })
            .collect();

        TokenCursor::new(token_stream, source_id)
    }

    #[session_test]
    fn current_returns_first_token(session: Session) {
        let cursor = make_cursor(&session, vec![TokenKind::Plus, TokenKind::Minus]);
        assert_eq!(cursor.current().kind, TokenKind::Plus);
    }

    #[session_test]
    fn current_returns_eof_on_empty_stream(session: Session) {
        let cursor = make_cursor(&session, vec![]);
        assert_eq!(cursor.current().kind, TokenKind::Eof);
    }

    #[session_test]
    fn advance_moves_to_next_token(session: Session) {
        let mut cursor = make_cursor(&session, vec![TokenKind::Plus, TokenKind::Minus]);
        assert_eq!(cursor.current().kind, TokenKind::Plus);
        cursor.advance();
        assert_eq!(cursor.current().kind, TokenKind::Minus);
    }

    #[session_test]
    fn advance_past_end_returns_eof(session: Session) {
        let mut cursor = make_cursor(&session, vec![TokenKind::Plus]);
        cursor.advance();
        assert_eq!(cursor.current().kind, TokenKind::Eof);
        // Advancing again should stay at EOF
        cursor.advance();
        assert_eq!(cursor.current().kind, TokenKind::Eof);
    }

    #[session_test]
    fn previous_returns_bof_at_start(session: Session) {
        let cursor = make_cursor(&session, vec![TokenKind::Plus, TokenKind::Minus]);
        assert_eq!(cursor.previous().kind, TokenKind::Bof);
    }

    #[session_test]
    fn previous_returns_previous_token_after_advance(session: Session) {
        let mut cursor = make_cursor(&session, vec![TokenKind::Plus, TokenKind::Minus]);
        cursor.advance();
        assert_eq!(cursor.previous().kind, TokenKind::Plus);
    }

    #[session_test]
    fn check_returns_true_for_matching_kind(session: Session) {
        let cursor = make_cursor(&session, vec![TokenKind::Plus]);
        assert!(cursor.check(TokenKind::Plus));
    }

    #[session_test]
    fn check_returns_false_for_non_matching_kind(session: Session) {
        let cursor = make_cursor(&session, vec![TokenKind::Plus]);
        assert!(!cursor.check(TokenKind::Minus));
    }

    #[session_test]
    fn eof_returns_false_when_not_at_end(session: Session) {
        let cursor = make_cursor(&session, vec![TokenKind::Plus]);
        assert!(!cursor.eof());
    }

    #[session_test]
    fn eof_returns_true_when_past_end(session: Session) {
        let mut cursor = make_cursor(&session, vec![TokenKind::Plus]);
        cursor.advance();
        assert!(cursor.eof());
    }

    #[session_test]
    fn eof_returns_true_on_empty_stream(session: Session) {
        let cursor = make_cursor(&session, vec![]);
        assert!(cursor.eof());
    }

    #[session_test]
    fn matches_advances_and_returns_true_on_match(session: Session) {
        let mut cursor = make_cursor(&session, vec![TokenKind::Plus, TokenKind::Minus]);
        let result = cursor.consume_if_matches(TokenKind::Plus).unwrap();
        assert!(result);
        assert_eq!(cursor.current().kind, TokenKind::Minus);
    }

    #[session_test]
    fn matches_does_not_advance_on_mismatch(session: Session) {
        let mut cursor = make_cursor(&session, vec![TokenKind::Plus, TokenKind::Minus]);
        let result = cursor.consume_if_matches(TokenKind::Star).unwrap();
        assert!(!result);
        assert_eq!(cursor.current().kind, TokenKind::Plus);
    }

    #[session_test]
    fn consume_returns_consumed_token_on_match(session: Session) {
        let mut cursor = make_cursor(&session, vec![TokenKind::Plus, TokenKind::Minus]);
        let token = cursor.consume(TokenKind::Plus, "expected plus").unwrap();
        assert_eq!(token.kind, TokenKind::Plus);
        assert_eq!(cursor.current().kind, TokenKind::Minus);
    }

    #[session_test]
    fn consume_returns_error_on_mismatch(session: Session) {
        let mut cursor = make_cursor(&session, vec![TokenKind::Plus]);
        let result = cursor.consume(TokenKind::Minus, "expected minus");
        assert!(result.is_err());
        // Should not have advanced
        assert_eq!(cursor.current().kind, TokenKind::Plus);
    }

    #[session_test]
    fn consume_error_message_contains_actual_token(session: Session) {
        let mut cursor = make_cursor(&session, vec![TokenKind::Plus]);
        let err = cursor
            .consume(TokenKind::Minus, "expected minus")
            .unwrap_err();
        let err_string = format!("{}", err);
        assert!(
            err_string.contains("Plus"),
            "Error should mention the actual token kind"
        );
    }

    #[session_test]
    fn eof_span_uses_last_token_end_offset(session: Session) {
        let source_id = session
            .sources()
            .add_source("test".to_string(), "test source".to_string());

        // Create tokens with specific offsets
        let token1 = Token {
            kind: TokenKind::Plus,
            span: Span::new(
                Loc {
                    source: source_id,
                    offset: 0,
                },
                1,
            ),
        };
        let token2 = Token {
            kind: TokenKind::Minus,
            span: Span::new(
                Loc {
                    source: source_id,
                    offset: 2,
                },
                1,
            ),
        };

        let mut cursor = TokenCursor::new(vec![token1, token2], source_id);
        cursor.advance();
        cursor.advance();

        // Now at EOF, the span should point to after the last token
        let eof_token = cursor.current();
        assert_eq!(eof_token.kind, TokenKind::Eof);
        assert_eq!(eof_token.span.start.offset, 3); // offset 2 + len 1 = 3
    }

    #[session_test]
    fn multiple_advances_and_previous_calls(session: Session) {
        let mut cursor = make_cursor(
            &session,
            vec![TokenKind::Plus, TokenKind::Minus, TokenKind::Star],
        );

        assert_eq!(cursor.current().kind, TokenKind::Plus);
        assert_eq!(cursor.previous().kind, TokenKind::Bof);

        cursor.advance();
        assert_eq!(cursor.current().kind, TokenKind::Minus);
        assert_eq!(cursor.previous().kind, TokenKind::Plus);

        cursor.advance();
        assert_eq!(cursor.current().kind, TokenKind::Star);
        assert_eq!(cursor.previous().kind, TokenKind::Minus);

        cursor.advance();
        assert_eq!(cursor.current().kind, TokenKind::Eof);
        assert_eq!(cursor.previous().kind, TokenKind::Star);
    }

    #[session_test]
    fn check_identifier_with_symbol(session: Session) {
        let sym = Symbol::intern("test");
        let cursor = make_cursor(&session, vec![TokenKind::Identifier(sym)]);
        assert!(cursor.check(TokenKind::Identifier(sym)));
        // Different symbol should not match
        let other_sym = Symbol::intern("other");
        assert!(!cursor.check(TokenKind::Identifier(other_sym)));
    }

    #[session_test]
    fn previous_at_eof_returns_last_token(session: Session) {
        let mut cursor = make_cursor(&session, vec![TokenKind::Plus, TokenKind::Minus]);
        cursor.advance(); // at Minus
        cursor.advance(); // at EOF
        assert_eq!(cursor.current().kind, TokenKind::Eof);
        assert_eq!(cursor.previous().kind, TokenKind::Minus);
    }

    #[session_test]
    fn consume_at_eof_returns_error(session: Session) {
        let mut cursor = make_cursor(&session, vec![TokenKind::Plus]);
        cursor.advance(); // Move to EOF
        let result = cursor.consume(TokenKind::Plus, "expected plus");
        assert!(result.is_err());
    }

    #[session_test]
    fn matches_at_eof_returns_false(session: Session) {
        let mut cursor = make_cursor(&session, vec![TokenKind::Plus]);
        cursor.advance(); // Move to EOF
        let result = cursor.consume_if_matches(TokenKind::Plus).unwrap();
        assert!(!result);
    }

    #[session_test]
    fn matches_eof_at_eof_returns_true(session: Session) {
        let mut cursor = make_cursor(&session, vec![TokenKind::Plus]);
        cursor.advance(); // Move to EOF
        let result = cursor.consume_if_matches(TokenKind::Eof).unwrap();
        assert!(result);
    }

    #[session_test]
    fn check_eof_at_end(session: Session) {
        let mut cursor = make_cursor(&session, vec![TokenKind::Plus]);
        cursor.advance();
        assert!(cursor.check(TokenKind::Eof));
    }

    #[session_test]
    fn consume_sequence_of_tokens(session: Session) {
        let mut cursor = make_cursor(
            &session,
            vec![TokenKind::OpenParen, TokenKind::Plus, TokenKind::CloseParen],
        );

        let open = cursor.consume(TokenKind::OpenParen, "expected (").unwrap();
        assert_eq!(open.kind, TokenKind::OpenParen);

        let plus = cursor.consume(TokenKind::Plus, "expected +").unwrap();
        assert_eq!(plus.kind, TokenKind::Plus);

        let close = cursor.consume(TokenKind::CloseParen, "expected )").unwrap();
        assert_eq!(close.kind, TokenKind::CloseParen);

        assert!(cursor.eof());
    }

    #[session_test]
    fn bof_token_has_zero_length_span(session: Session) {
        let cursor = make_cursor(&session, vec![TokenKind::Plus]);
        let bof = cursor.previous();
        assert_eq!(bof.kind, TokenKind::Bof);
        assert_eq!(bof.span.len, 0);
        assert_eq!(bof.span.start.offset, 0);
    }

    #[session_test]
    fn eof_token_has_zero_length_span(session: Session) {
        let mut cursor = make_cursor(&session, vec![TokenKind::Plus]);
        cursor.advance();
        let eof = cursor.current();
        assert_eq!(eof.kind, TokenKind::Eof);
        assert_eq!(eof.span.len, 0);
    }
}
