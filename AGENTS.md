# Pax Language - AI Agent Guide

This document provides a high-level overview of the Pax project for AI coding agents and contributors.

## Project Overview

**Pax** is an experimental systems programming language focused on OS/kernel development. The project aims to provide better ergonomics than Rust while maintaining zero-cost abstractions and predictable performance. Pax features complete compile-time evaluation (comptime) for rich metaprogramming capabilities, similar to Zig.

### Project Status

This project is in the **experimental/research** phase. Expect significant changes to language design, compiler architecture, and APIs.

### Key Characteristics

- **Domain**: OS/kernel development and systems programming
- **Type System**: Static typing with type inference
- **Memory Management**: Manual with runtime checks initially (Zig-style), ownership/borrow checking pre-1.0
- **Paradigms**: Imperative/procedural with generics and parametric polymorphism
- **Error Handling**: Result types (Rust-style)
- **Compilation**: Ahead-of-time (AOT) with comptime metaprogramming
- **Backend**: Cranelift code generator
- **Platforms**: Cross-platform (Linux, macOS, Windows, embedded, bare-metal, OS kernels)

### Repository Structure

This is a Rust workspace with the following crates:

- **pax**: Core compiler library (tokenizer, parser, AST, PIX IR, compilation pipeline)
- **pax-macros**: Procedural macros for the compiler
- **paxc**: Command-line compiler interface

## Documentation

- **Language Design**: See `docs/LANGUAGE_DESIGN.md` for language goals, principles, and feature overview
- **Compiler Architecture**: See `docs/ARCHITECTURE.md` for detailed compiler pipeline and implementation
- **API Documentation**: Run `cargo doc --open` to view detailed API docs

## Code Style & Contribution Guidelines

### Rust Code Style

- Use **standard rustfmt** for all Rust code formatting
- Run `cargo fmt` before committing
- Prefer **self-documenting code** with minimal inline comments
- **Comprehensively document** all public APIs with doc comments (`///`)
- Explain **why**, not **what** in comments when they are necessary
- Keep functions small and focused

### Code Organization

- Follow existing module structure
- Keep related functionality together
- Use `mod.rs` for module public interfaces
- Internal implementation details in separate files

### Testing

Write tests for all new features and bug fixes:

- **Unit tests**: Test individual components in isolation (in same file as implementation)
- **Integration tests**: Test full compilation pipeline (in `tests/` directory)
- **Golden/snapshot tests**: Compare compiler output against baseline files (`.ron` format for AST)

Run tests with:

```bash
cargo test
```

Update golden test baselines when intentionally changing output:

```bash
PAX_UPDATE_BASELINES=1 cargo test
```

### Error Handling

- Use the `Result<T>` type for fallible operations
- Define specific error types in `pax/src/error.rs`
- Provide helpful error messages with source location spans
- Avoid panics in library code; reserve for truly unrecoverable errors

### Naming Conventions

- **Types**: `PascalCase` (e.g., `TokenKind`, `BinaryExpr`)
- **Functions/methods**: `snake_case` (e.g., `parse_expression`, `emit_code`)
- **Constants**: `SCREAMING_SNAKE_CASE` (e.g., `MAX_DEPTH`)
- **Modules**: `snake_case` (e.g., `tokenizer`, `ast`)

### When Making Changes

1. Read existing code in the relevant area first
2. Understand the current architecture before proposing changes
3. Keep changes focused and minimal
4. Update tests to reflect new behavior
5. Ensure `cargo test` and `cargo clippy` pass
6. Update documentation for public API changes

## Building and Running

Build the project:

```bash
cargo build
```

Run the compiler:

```bash
cargo run --bin paxc -- input.pax --emit ast
```

Currently supported emit formats:

- `ast`: Emit abstract syntax tree as RON file

## Questions?

This is an experimental project. If you have questions about design decisions or implementation approaches, check:

1. This document for high-level guidance
2. `docs/LANGUAGE_DESIGN.md` for language philosophy
3. `docs/ARCHITECTURE.md` for compiler implementation details
4. Source code comments and API docs
5. Git history and commit messages for context
