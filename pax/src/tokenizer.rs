use crate::sources::{Loc, Span};

macro_rules! keywords {
    ($($name:ident = $s:expr),* $(,)?) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum Keyword {
            $(
               $name,
            )*
        }

        impl std::str::FromStr for Keyword {
            type Err = ();

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $(
                        $s => Ok(Keyword::$name),
                    )*
                    _ => Err(()),
                }
            }
        }
    };
}

/// Represents the different kinds of tokens that can be produced by the tokenizer
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    /// An identifier or keyword, represented by a Symbol
    Identifier,
    /// A keyword or other reserved word that cannot be used as an identifier
    Keyword(Keyword),
    /// An integer literal (e.g. "42", "-42")
    Integer,
    /// A floating-point literal (e.g. "3.14", "-3.14e10")
    Float,
    /// A string literal (e.g. "hello")
    String,
    /// An operator (e.g. "+", "-", "*", "/", "==")
    Operator(Operator),
    /// Assignment token (=)
    Assign,
    /// An opening parenthesis "("
    OpenParen,
    /// A closing parenthesis ")"
    CloseParen,
    /// An opening bracket "["
    OpenBracket,
    /// A closing bracket "]"
    CloseBracket,
    /// An opening brace "{"
    OpenBrace,
    /// A closing brace "}"
    CloseBrace,
    /// A comma separator
    Comma,
    /// A semicolon statement terminator
    Semicolon,
    /// End of file marker
    Eof,

    /// Keywords
    KFun,
    KReturn,
}

keywords! {
    Fun = "fun",
    Return = "return",
    Let = "let",
}

/// Represents the different operators that can be recognized
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    /// Addition operator (+)
    Add,
    /// Subtraction operator (-)
    Subtract,
    /// Multiplication operator (*)
    Multiply,
    /// Division operator (/)
    Divide,
    /// Equality operator (==)
    Equals,
}

/// Represents a single token in the source code
#[derive(Debug, Clone)]
pub struct Token {
    /// The kind of token
    pub kind: TokenKind,
    /// The span of the token in the source code
    pub span: Span,
}

impl Token {
    /// Create a new token
    pub fn new(kind: TokenKind, span: Span) -> Self {
        Self { kind, span }
    }

    /// Get the end position (start + len) of this token
    pub fn span(&self) -> Span {
        self.span
    }
}

/// A cursor over the source text that tracks position and provides helper methods
struct Cursor<'a> {
    /// The source text being tokenized
    source: &'a str,
    /// The current position in the source
    pos: Loc,
    /// The character iterator
    chars: std::iter::Peekable<std::str::Chars<'a>>,
}

impl<'a> Cursor<'a> {
    /// Create a new cursor for the given source text
    fn new(source: &'a str, start: Loc) -> Self {
        Self {
            source,
            pos: start,
            chars: source.chars().peekable(),
        }
    }

    /// Get the current position
    fn pos(&self) -> Loc {
        self.pos
    }

    /// Peek at the next character without advancing
    fn peek(&mut self) -> Option<char> {
        self.chars.peek().copied()
    }

    /// Consume and return the next character, advancing the position
    fn next(&mut self) -> Option<char> {
        self.chars.next().map(|c| {
            self.pos = self.pos.add(1);
            c
        })
    }

    /// Consume characters while the predicate returns true
    fn consume_while<F>(&mut self, mut predicate: F) -> usize
    where
        F: FnMut(char) -> bool,
    {
        let start = self.pos;
        while let Some(&c) = self.chars.peek() {
            if !predicate(c) {
                break;
            }
            self.chars.next();
            self.pos = self.pos.add(1);
        }
        (self.pos.offset - start.offset) as usize
    }

    /// Check if we're at the end of the source
    fn is_eof(&self) -> bool {
        self.pos.offset >= self.source.len()
    }

    /// Get the source text
    fn source(&self) -> &str {
        self.source
    }
}

/// A tokenizer that converts source text into a sequence of tokens
pub struct Tokenizer<'a> {
    /// The cursor over the source text
    cursor: Cursor<'a>,
}

impl<'a> Tokenizer<'a> {
    /// Create a new tokenizer for the given source text
    pub fn new(source: &'a str, start: Loc) -> Self {
        Self {
            cursor: Cursor::new(source, start),
        }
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
            // Look ahead to see if this is a negative number
            let next_is_digit = self.cursor.source[self.cursor.pos().offset + 1..]
                .chars()
                .next()
                .map_or(false, |next| next.is_ascii_digit());
            if next_is_digit {
                self.consume_number()
            } else {
                self.cursor.next(); // consume the minus
                Token::new(
                    TokenKind::Operator(Operator::Subtract),
                    Span::new(self.cursor.pos().add(-1), 1),
                )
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
            '+' => Some(Token::new(
                TokenKind::Operator(Operator::Add),
                Span::new(start, 1),
            )),
            '-' => Some(Token::new(
                TokenKind::Operator(Operator::Subtract),
                Span::new(start, 1),
            )),
            '*' => Some(Token::new(
                TokenKind::Operator(Operator::Multiply),
                Span::new(start, 1),
            )),
            '/' => Some(Token::new(
                TokenKind::Operator(Operator::Divide),
                Span::new(start, 1),
            )),
            '=' => {
                if let Some('=') = self.cursor.peek() {
                    self.cursor.next();
                    Some(Token::new(
                        TokenKind::Operator(Operator::Equals),
                        Span::new(start, 2),
                    ))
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
        if let Ok(keyword) = text.parse() {
            Token::new(TokenKind::Keyword(keyword), Span::new(start, total_len))
        } else {
            Token::new(TokenKind::Identifier, Span::new(start, total_len))
        }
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
    pub fn tokenize(&mut self) -> Vec<Token> {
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
        &self.cursor.source()[span.start().offset..span.end().offset]
    }
}

#[cfg(test)]
mod tests {
    use cranelift_entity::EntityRef;

    use crate::sources::SourceRef;

    use super::*;

    fn create_tokenizer(input: &str) -> Tokenizer {
        let zero_loc = Loc::start_of(SourceRef::new(1));
        Tokenizer::new(input, zero_loc)
    }

    #[test]
    fn identifier() {
        let mut tokenizer = create_tokenizer("hello");
        let token = tokenizer.next_token();
        assert!(matches!(token.kind, TokenKind::Identifier));
    }

    #[test]
    fn keyword() {
        let mut tokenizer = create_tokenizer("fun");
        let token = tokenizer.next_token();
        assert!(matches!(token.kind, TokenKind::Keyword(Keyword::Fun)));
    }

    #[test]
    fn mixed() {
        let mut tokenizer = create_tokenizer("fun hello");
        let tokens = tokenizer.tokenize();
        assert_eq!(tokens.len(), 3); // fn, hello, EOF
        assert!(matches!(tokens[0].kind, TokenKind::Keyword(Keyword::Fun)));
        assert!(matches!(tokens[1].kind, TokenKind::Identifier));
        assert!(matches!(tokens[2].kind, TokenKind::Eof));
    }

    #[test]
    fn operators() {
        let mut tokenizer = create_tokenizer("+ - * / = == ");
        let tokens = tokenizer.tokenize();
        assert_eq!(tokens.len(), 7); // 6 operators + EOF
        assert!(matches!(tokens[0].kind, TokenKind::Operator(Operator::Add)));
        assert!(matches!(
            tokens[1].kind,
            TokenKind::Operator(Operator::Subtract)
        ));
        assert!(matches!(
            tokens[2].kind,
            TokenKind::Operator(Operator::Multiply)
        ));
        assert!(matches!(
            tokens[3].kind,
            TokenKind::Operator(Operator::Divide)
        ));
        assert!(matches!(tokens[4].kind, TokenKind::Assign));
        assert!(matches!(
            tokens[5].kind,
            TokenKind::Operator(Operator::Equals)
        ));
        assert!(matches!(tokens[6].kind, TokenKind::Eof));
    }

    #[test]
    fn grouping() {
        let mut tokenizer = create_tokenizer("()[<>]{}");
        let tokens = tokenizer.tokenize();
        assert_eq!(tokens.len(), 7); // 6 grouping tokens + EOF
        assert!(matches!(tokens[0].kind, TokenKind::OpenParen));
        assert!(matches!(tokens[1].kind, TokenKind::CloseParen));
        assert!(matches!(tokens[2].kind, TokenKind::OpenBracket));
        assert!(matches!(tokens[3].kind, TokenKind::CloseBracket));
        assert!(matches!(tokens[4].kind, TokenKind::OpenBrace));
        assert!(matches!(tokens[5].kind, TokenKind::CloseBrace));
        assert!(matches!(tokens[6].kind, TokenKind::Eof));
    }

    #[test]
    fn assignment() {
        let mut tokenizer = create_tokenizer("let x = 42");
        let tokens = tokenizer.tokenize();
        assert_eq!(tokens.len(), 5); // 4 tokens + EOF
        assert!(matches!(tokens[0].kind, TokenKind::Keyword(Keyword::Let)));
        assert!(matches!(tokens[1].kind, TokenKind::Identifier));
        assert!(matches!(tokens[2].kind, TokenKind::Assign));
        assert!(matches!(tokens[3].kind, TokenKind::Integer));
        assert!(matches!(tokens[4].kind, TokenKind::Eof));
    }

    #[test]
    fn function_def() {
        let mut tokenizer = create_tokenizer("fun main() { }");
        let tokens = tokenizer.tokenize();
        assert_eq!(tokens.len(), 7); // 6 tokens + EOF
        assert!(matches!(tokens[0].kind, TokenKind::Keyword(Keyword::Fun)));
        assert!(matches!(tokens[1].kind, TokenKind::Identifier));
        assert!(matches!(tokens[2].kind, TokenKind::OpenParen));
        assert!(matches!(tokens[3].kind, TokenKind::CloseParen));
        assert!(matches!(tokens[4].kind, TokenKind::OpenBrace));
        assert!(matches!(tokens[5].kind, TokenKind::CloseBrace));
        assert!(matches!(tokens[6].kind, TokenKind::Eof));
    }

    #[test]
    fn empty() {
        let mut tokenizer = create_tokenizer("");
        let token = tokenizer.next_token();
        assert!(matches!(token.kind, TokenKind::Eof));
    }
}
