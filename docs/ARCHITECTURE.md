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
[PIX Generator] → PIX (Pax Intermediate eXpression) — untyped, flat
    ↓
[PIX Evaluator] → PIXe (evaluated) — typed SSA, per-function, with ownership ops
    ↓
[Cranelift Codegen] → Machine Code / Object Files
    ↓
[Linker] → Executable
```

### Current Implementation Status

As of now, the compiler implements:

- **Tokenizer**: Lexical analysis complete (identifiers, keywords, literals, operators, type annotation tokens)
- **Parser**: Expression, function, and let-binding parsing with type annotations
- **AST**: Core AST node definitions including `TypeExpr`, `Param`, `LetStmt`
- **PIX IR**: Untyped intermediate representation with type-carrying instructions (`Param`, `Alloc`, `Move`, `Copy`, `TyPtr`, `TyPtrMut`), text formatter
- **PIXe IR**: Typed SSA intermediate representation with per-function instruction streams, ownership operations (`move`, `borrow`, `drop`), lifetime tracking, constant folding
- **PIX Evaluator**: Bridges PIX → PIXe (name resolution, type resolution, literal coercion, comptime constant folding, reachability analysis)
- **Cranelift Backend**: Scaffolded, basic string-only codegen (reads AST directly, not yet consuming PIXe)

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
function     → 'fun' IDENTIFIER '(' params? ')' (':' type)? block
params       → param (',' param)*
param        → IDENTIFIER ':' type
type         → primitive | '*' type | '*' 'mut' type
primitive    → 'u8' | 'u16' | 'u32' | 'u64' | 'i8' | 'i16' | 'i32' | 'i64' | 'f32' | 'f64' | 'bool'
block        → '{' statement* '}'
statement    → let_stmt | expr_stmt | block
let_stmt     → 'let' IDENTIFIER ':' type '=' expression ';'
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
- `FunctionDef`: Name, typed parameters (`Vec<Param>`), optional return type (`TypeExpr`), body
- `Param`: Named, typed function parameter (`name: Symbol`, `ty: TypeExpr`)
- `TypeExpr`: Type annotations — `Primitive`, `Ptr`, `PtrMut` variants
- `PrimitiveType`: Built-in types (`u8`–`u64`, `i8`–`i64`, `f32`, `f64`, `bool`)
- `Stmt`: Statements (expression statements, let bindings, blocks)
- `LetStmt`: Local variable binding (`name: Symbol`, `ty: TypeExpr`, `initializer: Expr`)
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
- `Inst`: Enum with instruction variants (literals, arithmetic, comparisons, blocks, functions with typed params/return types, calls, declarations, local bindings via `Alloc`/`Move`/`Copy`, type constructors `TyPtr`/`TyPtrMut`, debug, errors)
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
- `ScopeFrame::Block`: Function/block scope (for lexical nesting)
- `ScopeFrame::Local`: Local variable bindings (`IndexMap<Symbol, Ref>`) — `Alloc` slots registered here, resolved via `Copy` on name lookup

### Phase 4: PIX Evaluation (PIXe Generation)

**Module**: `pax/src/pixe/`

PIXe (Pax Intermediate eXpression, evaluated) is the typed SSA intermediate representation produced by evaluating PIX. Unlike PIX, PIXe organizes code into a function table with per-function instruction streams, explicit types on all values, and first-class ownership operations.

**PIXe Characteristics**:

- Typed SSA: every instruction produces a typed value (`%N:type`)
- Per-function instruction streams (not one flat stream for the whole module)
- Explicit ownership: `move`, `borrow` (shared/exclusive), and `drop` instructions
- Lifetime tracking with named lifetimes for borrow scopes
- Function table with export table for externally-visible entry points
- Spans preserved on every instruction for error reporting

**Key Types** (see `pax/src/pixe/inst.rs`):

- `PixeModule`: Module containing `MonoVec<Func>` function table and `Vec<(Id<Func>, Symbol)>` export table
- `Func`: Function with name, params, return type, body `MonoVec<Inst>`, and lifetimes
- `Inst`: Typed instruction enum — constants, arithmetic, comparison, logic, function calls, returns, ownership operations
- `Type`: Concrete type enum — `U8`–`Bool`, `Void`, `Ptr(Box<Type>)`, `PtrMut(Box<Type>)`
- `BorrowKind`: `Shared` or `Exclusive`
- `Lifetime(Symbol)`: Named lifetime for borrow tracking

**PIX Evaluator** (`PixEval`, see `pax/src/pixe/eval.rs`):

The evaluator is the sole bridge between PIX and PIXe. It reads a `PixStream` and produces a `PixeModule` through several phases:

1. **Namespace discovery**: Scan root `DeclStruct` to build module-level name → PIX ID map
2. **Root collection**: Find root functions (e.g., `main`) in the namespace
3. **Function evaluation**: Process each reachable function with a work queue for transitive call discovery
4. **Export table**: Root functions are marked as exports
5. **Call patching**: Resolve callee references after all functions are processed

Within each function, the evaluator performs:

- **Name resolution**: `DeclVal` → concrete PIXe references (functions or local slots)
- **Type resolution**: PIX `Ref` predefined types → `pixe::Type`
- **Literal coercion**: `LitInt`/`LitFloat` coerced to context type, `LitStr` → `Ptr(U8)`
- **Constant folding**: Arithmetic on compile-time-known values
- **Ownership emission**: `Move` for value transfers, `Drop` at scope end
- **Lifetime generation**: Fresh named lifetimes for borrow scopes

**PIXe Text Format** (`PixeFmt`, see `pax/src/pixe/fmt.rs`):

Human-readable format for debugging and snapshot testing:

```
export fun main[@0]() -> void:
  %0:i32 = const 42 at 2:18
  %1:i32 = move %0 at 2:5
  drop %1 at 1:1

fun helper[@1](x: i32) -> i32:
  %0:i32 = const 0 at 4:15
  %1:i32 = add %0, %0 at 5:5
  drop %0 at 3:1
```

Features:
- `export` prefix on exported functions
- `@N` function IDs in brackets after name
- `%N:type` for typed instruction results
- `at LINE:COL` source location on every instruction
- Void/effectful instructions (e.g., `drop`, `ret`) omit the `%N:type =` prefix

### Phase 5: Comptime Evaluation

**Module**: Partially implemented in `pax/src/pixe/eval.rs`

The comptime interpreter executes compile-time-evaluable code to produce optimized output.

**Currently Implemented**:

- **Constant folding**: Arithmetic on literal integer and float values (add, sub, mul, div)
- **Integer overflow detection**: Validate literal values fit their annotated type
- **Literal type coercion**: Coerce untyped literals to their context type

**Future** (not yet implemented):

- **Comptime function calls**: Execute entire functions at compile time
- **Type-level computation**: Generate types based on compile-time values
- **Code generation**: Emit functions and data structures procedurally
- **Static assertions**: Validate invariants during compilation

This is similar to Zig's comptime model, allowing rich metaprogramming capabilities.

### Phase 6: Code Generation (Cranelift)

**Module**: `pax/src/codegen/` (scaffolded)

The backend uses [Cranelift](https://github.com/bytecodealliance/wasmtime/tree/main/cranelift) to generate machine code:

**Why Cranelift?**

- Fast compilation (suitable for AOT with quick iteration)
- Good code quality for systems programming
- Maintained by Bytecode Alliance (used in Wasmtime)
- Lower-level control than LLVM with simpler interface

**Lowering Process** (planned):

1. Translate PIXe to Cranelift IR (currently reads AST directly as a stopgap)
2. Run Cranelift's optimization passes
3. Generate machine code for target architecture
4. Emit object files (ELF, Mach-O, PE/COFF)

**Note**: The current codegen reads the AST directly and only supports basic string-literal programs. Future work will switch to consuming the `PixeModule` as input.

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

PIXe snapshot tests in `tests/pixe.rs` follow the same pattern: discover `testdata/pixe/*.pax` files, run the full pipeline (tokenize → parse → PIX gen → PIXe eval), format via `PixeFmt`, and compare with `assert_snapshot!`.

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
paxc input.pax --emit [ast|pix|pixe|binary] -o output_dir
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
