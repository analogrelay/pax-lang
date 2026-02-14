# Pax Compiler Architecture

This document describes the architecture of the Pax compiler, its internal organization, and the compilation pipeline.

## Overview

The Pax compiler (`paxc`) is a pass-based, ahead-of-time compiler that transforms Pax source code into native machine code. The compiler is written in Rust and organized as a library (`pax`) with a command-line interface (`paxc`).

### High-Level Pipeline

```
Source Code (.pax)
    ↓
[Tokenizer] → Tokens
    ↓
[Parser] → Abstract Syntax Tree (AST)
    ↓
[PIX Generator] → PIX (Pax Intermediate eXpression) — untyped
    ↓
[Semantic Analysis] → Type resolution, symbol resolution, comptime evaluation
    ↓
[Cranelift Codegen] → Machine Code / Object Files
    ↓
[Linker] → Executable
```

### Current Implementation Status

As of now, the compiler implements:

- **Tokenizer**: Lexical analysis complete
- **Parser**: Basic expression and function parsing
- **AST**: Core AST node definitions
- **PIX IR**: Untyped intermediate representation, lowering from AST, text formatter
- **Semantic Analysis**: Not yet implemented (type resolution, symbol resolution)
- **Comptime Interpreter**: Not yet implemented
- **Cranelift Backend**: Scaffolded, basic string-only codegen

## Compilation Phases

### Phase 1: Lexical Analysis (Tokenization)

**Module**: `pax/src/tokenizer.rs`

The tokenizer converts raw source text into a stream of tokens. It handles:

- **Identifiers and keywords**: `fun`, `if`, `return`, etc.
- **Literals**: Integers, floats, strings
- **Operators**: `+`, `-`, `*`, `/`, `==`, etc.
- **Delimiters**: `(`, `)`, `{`, `}`, `[`, `]`, `,`, `;`
- **Built-in prefix**: `@` for compiler built-ins
- **Whitespace and comments**: Skipped, not preserved

**Key Types**:

- `Token`: Represents a single token with kind and source span
- `TokenKind`: Enum of all token types
- `Tokenizer`: Iterator over tokens from source text

**Implementation Details**:

- Uses a `Cursor` type for tracking position in source
- Maintains source locations (`Span`) for error reporting
- Peekable iterator interface for lookahead

### Phase 2: Syntactic Analysis (Parsing)

**Module**: `pax/src/parser.rs`, `pax/src/ast/`

The parser consumes tokens and builds an Abstract Syntax Tree (AST). It uses a recursive descent parser with the following structure:

**Grammar** (simplified, current implementation):

```
module       → function*
function     → 'fun' IDENTIFIER '(' ')' block
block        → '{' statement* '}'
statement    → expr_stmt | block
expr_stmt    → expression ';'?
expression   → equality
equality     → comparison ( '==' comparison )*
comparison   → term ( ('<' | '>') term )*
term         → factor ( ('+' | '-') factor )*
factor       → unary ( ('*' | '/') unary )*
unary        → ('-' | '!') unary | call
call         → primary ( '(' arguments? ')' )*
primary      → NUMBER | STRING | IDENTIFIER | '(' expression ')'
```

**AST Node Types** (see `pax/src/ast/nodes.rs`):

- `Module`: Top-level container for all items
- `Item`: Function definitions (more variants planned)
- `FunctionDef`: Name, parameters, body
- `Stmt`: Statements (expression statements, blocks)
- `Expr`: Expressions (literals, names, calls, binary/unary ops, grouping)

**Key Design Decisions**:

- All nodes carry source `Span` for error reporting
- Identifiers stored as interned `Symbol` (not `String`) for efficiency
- Immutable AST (no mutation after parsing)
- Serialize with `serde` for debugging and golden tests

### Phase 3: PIX Generation

**Module**: `pax/src/pix/`

PIX (Pax Intermediate eXpression) is the mid-level intermediate representation generated directly from the AST. PIX is **untyped** — it preserves the structure of the source code without type information, deferring type resolution and symbol resolution to a later semantic analysis phase.

**PIX Characteristics**:

- Untyped flat instruction stream (not SSA, not a graph)
- Instructions stored in a `MonoVec<Inst>` and referenced by `Id<Inst>`
- Sub-sequences represented as `InstRange` (half-open range of instruction indexes)
- Predefined constants (`Ref` enum) for built-in types and values avoid extra instructions
- Namespace-level declaration names tracked separately via `IndexMap<Id<Inst>, Symbol>`
- Topological ordering: sub-expressions emitted before containing expressions

**Key Types**:

- `PixStream`: Append-only instruction stream with namespace labels
- `Inst`: Enum with 19 instruction variants (literals, arithmetic, comparisons, blocks, functions, calls, declarations, debug, errors)
- `Ref`: Reference to an instruction result or a predefined constant (types like `@ty.u32`, values like `@val.true`)
- `InstRange`: Contiguous range of instructions for block bodies, argument lists
- `PixGen`: AST-to-PIX lowerer with scope chain tracking

**Lowering Process** (`PixGen`):

1. Push a namespace scope for the module
2. Emit instructions for each top-level item (functions)
3. For functions: emit `BlockInline` wrapper, lower body, emit `Func`, `BreakInline`, register name in namespace
4. For expressions: recursive descent emitting instructions in topological order
5. Wrap everything in a root `DeclStruct` representing the module

**Text Format** (`PixFmt`):

The PIX text format is a human-readable representation for debugging and snapshot testing:

- `%N` for instruction references
- Dotted tag names (`lit.int`, `decl.struct`, `block.inline`, etc.)
- `@ty.*` / `@val.*` for predefined constants
- 2-space indentation for block hierarchy
- `at LINE:COL` source location annotations
- Namespace labels (`name: %N = ...`)

**Scope Chain**:

`PixGen` maintains a `Vec<ScopeFrame>` tracking lexical context:

- `ScopeFrame::Namespace`: Module-level scope with `IndexMap<Symbol, Id<Inst>>` for declaration names
- `ScopeFrame::Block`: Function/block scope (no bindings yet — local variables will be added in future)

### Phase 4: Semantic Analysis

**Module**: (not yet implemented)

Semantic analysis operates on the PIX stream to perform:

1. **Symbol Resolution**: Resolve `DeclVal` instructions to their declarations
2. **Type Inference & Checking**: Infer and validate types for all instructions
3. **Comptime Evaluation**: Interpret comptime-eligible code at compile time

This phase will annotate or transform the PIX stream with type information and resolved references.

### Phase 5: Comptime Interpretation

**Module**: (not yet implemented)

The comptime interpreter executes PIX code and produces "evaluated PIX" (ePIX) for use in later compilation stages.

- **Type-level computation**: Generate types based on compile-time values
- **Code generation**: Emit functions and data structures procedurally
- **Constant evaluation**: Compute constant values at compile time
- **Static assertions**: Validate invariants during compilation

**Comptime Execution Model**:

1. Interpret PIX instructions in compiler
2. Update semantic context, symbol tables, and type information
3. Emit ePIX artifacts
4. Continue compilation with generated artifacts

This is similar to Zig's comptime model, allowing rich metaprogramming capabilities.

### Phase 6: Code Generation (Cranelift)

**Module**: (not yet implemented)

The backend uses [Cranelift](https://github.com/bytecodealliance/wasmtime/tree/main/cranelift) to generate machine code:

**Why Cranelift?**

- Fast compilation (suitable for AOT with quick iteration)
- Good code quality for systems programming
- Maintained by Bytecode Alliance (used in Wasmtime)
- Lower-level control than LLVM with simpler interface

**Lowering Process**:

1. Translate ePIX to Cranelift IR
2. Run Cranelift's optimization passes
3. Generate machine code for target architecture
4. Emit object files (ELF, Mach-O, PE/COFF)

**Target Architectures** (planned):

- x86-64 (primary)
- ARM64 (secondary)
- RISC-V (future)

### Phase 7: Linking

The final executable is produced by a system linker:

- Use standard linkers (`ld`, `lld`, `link.exe`)
- Link against C runtime or operate freestanding
- Support for static and dynamic linking

## Infrastructure Components

### Source Management

**Module**: `pax/src/sources.rs`

The `Sources` type manages input files and provides:

- **File loading**: Read source files from the filesystem
- **Source mapping**: Track file names, content, and byte positions
- **Span tracking**: Map byte ranges to file locations (for errors)
- **Multi-file support**: Handle multiple compilation units

**Key Types**:

- `Sources`: Container for all source files
- `SourceId`: Opaque handle to a source file
- `Loc`: A byte position in a specific source file
- `Span`: A range of bytes in a source file (for AST nodes and errors)

### String Interning

**Module**: `pax/src/interner.rs`

Identifiers and strings are interned for efficiency:

- **Symbol**: Interned string reference (copy-able, comparable by integer)
- **Interner**: Global string interning table
- Keywords pre-interned as constants in `pax/src/symbols.rs`

Benefits:

- Fast equality comparison (compare integers)
- Reduced memory usage (one copy per unique string)
- Cache-friendly (small symbols fit in CPU cache)

### Error Handling

**Module**: `pax/src/error.rs`

The compiler uses `Result<T, Error>` for all fallible operations:

**Error Structure**:

- `ErrorKind`: Category of error (parser, type checker, etc.)
- `Error`: Full error with details and source span
- `Result<T>`: Alias for `std::result::Result<T, Error>`

**Error Reporting** (planned):

- Rich error messages with source snippets
- Suggestions for common mistakes
- Multiple errors reported together (not fail-fast)

### Compilation Context

**Module**: `pax/src/compilation.rs`, `pax/src/context.rs`

`Compilation` represents a single compilation session:

- Manages source files
- Stores compiler options and flags
- Coordinates compilation passes
- Caches intermediate results (for incremental compilation, future)

## Architectural Patterns

### Pass-Based Pipeline

The compiler is organized as a series of sequential transformation passes:

1. Each pass has a well-defined input and output
2. Passes are largely independent (loose coupling)
3. Intermediate representations between passes
4. Easy to debug by inspecting IR at each stage

### Symbol Interning

As described above, strings are interned globally:

- Reduces allocations and memory usage
- Faster comparisons and hashing
- Simplified lifetime management

### Span Tracking

Every AST node and token carries a `Span`:

- Used for error reporting with source context
- Preserved through all compilation phases
- Enables IDE features (future: LSP server)

## Testing Strategy

### Unit Tests

Each module has inline unit tests (`#[cfg(test)]`):

- Test individual functions and data structures
- Mock dependencies where needed
- Fast execution (no I/O when possible)

### Integration Tests

**Directory**: `pax/tests/`

End-to-end tests of the compilation pipeline:

- Parse `.pax` files and verify AST
- Test error handling and reporting
- Validate code generation output

### Golden Tests

**Pattern**: Compare output against checked-in baseline files

For example, `tests/parser/` contains:

- `hello_world.pax`: Source file
- `hello_world.ron`: Expected AST serialized as RON

PIX snapshot tests in `tests/pix.rs` use `insta::glob!` to discover `testdata/pix/*.pax` files, generate PIX and format it via `PixFmt`, then compare with `assert_snapshot!`.

Tests parse the `.pax` file and compare against baselines. Update baselines with:

```bash
PAX_UPDATE_BASELINES=1 cargo test
```

### Future: Fuzzing

Plan to add fuzzing for:

- Tokenizer robustness (invalid UTF-8, malformed input)
- Parser crash resistance (deeply nested expressions)
- Type checker soundness (ensure no panics on valid AST)

## Tooling

### Compiler CLI (`paxc`)

**Module**: `paxc/src/main.rs`

Command-line interface for the compiler:

```bash
paxc input.pax --emit [ast|pix|binary] -o output_dir
```

**Flags** (planned):

- `--emit`: Choose output format
- `-O`: Optimization level
- `--target`: Target architecture
- `--debug`: Include debug symbols

### Future Tools

- **Language Server (LSP)**: IDE integration
- **Build tool**: Package management and builds
- **Debugger support**: DWARF debug info generation
- **Profiler**: Performance analysis tools

## Dependencies

Key external crates used:

- **serde**: Serialization for debugging and tests
- **scoped-tls**: Thread-local storage for interner
- **parking_lot**: Better synchronization primitives
- **indexmap**: Order-preserving hash maps
- **id-arena**: Arena with typed IDs
- **typed-arena**: Fast typed arena allocator
- **bumpalo**: Bump allocator for temporary data
- **pax-macros**: Internal procedural macros
- **cranelift** (planned): Code generation backend

## Performance Considerations

### Compilation Speed

Target compilation speed goals:

- Simple program (<100 LOC): Sub-second
- Medium program (1000-5000 LOC): A few seconds
- Large program (50k+ LOC): Under a minute

Strategies:

- Incremental compilation (future)
- Parallel compilation units
- Fast passes (avoid exponential algorithms)
- Efficient data structures (arenas, interning)

### Memory Usage

Compiler memory should scale linearly with input size:

- Use arenas to reduce allocation overhead
- Stream-based processing where possible
- Clear intermediate data after each pass

## Extensibility

### Adding New Syntax

1. Update `TokenKind` in `tokenizer.rs`
2. Add tokenization logic in `Tokenizer`
3. Add AST nodes in `ast/nodes.rs`
4. Update parser in `parser.rs`
5. Add tests in `tests/parser/`

### Adding New IR Passes

1. Define pass input/output types
2. Implement pass logic in new module
3. Integrate into `Compilation`
4. Add pass-specific tests

### Adding Built-in Functions

1. Reserve `@name` in tokenizer (if needed)
2. Handle in semantic analysis
3. Lower to PIX or Cranelift intrinsic
4. Document in language reference

## Future Architectural Improvements

### Incremental Compilation

Track dependencies between compilation units:

- Only recompile changed modules
- Cache intermediate results (AST, PIX)
- Query-based architecture (like rustc)

### Parallel Compilation

Compile independent modules in parallel:

- Thread pool for compilation tasks
- Synchronization for shared state (interner, errors)

### Query-Based Architecture

Adopt a query-based model (like Salsa, used in rust-analyzer):

- Demand-driven compilation
- Automatic incrementalization
- Better caching and invalidation

This would be a significant architectural shift from the current pass-based model.

## References

- **Cranelift**: <https://github.com/bytecodealliance/wasmtime/tree/main/cranelift>
- **Rust Compiler**: <https://rustc-dev-guide.rust-lang.org/>
- **Zig Compiler**: <https://github.com/ziglang/zig>
- **Engineering a Compiler** (Cooper & Torczon): Textbook reference

## Contributing to Architecture

When making architectural changes:

1. Understand the current design first
2. Propose changes as RFCs (for major changes)
3. Ensure changes align with language goals
4. Measure performance impact
5. Update this document with changes
6. Add tests for new components

This is an evolving architecture. Early-stage decisions may change based on experience and requirements.
