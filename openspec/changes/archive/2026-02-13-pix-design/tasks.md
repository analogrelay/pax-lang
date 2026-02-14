## 1. Module Structure and Core Types

- [x] 1.1 Create `pax/src/pix/mod.rs` with module declarations (`mod inst; mod gen; mod fmt;`) and public re-exports (`PixStream`, `Inst`, `Ref`, `InstRange`, `PixGen`)
- [x] 1.2 Register the `pix` module in `pax/src/lib.rs` (`pub mod pix;`)
- [x] 1.3 Define `InstRange` type in `pax/src/pix/inst.rs` — a struct with `start: Id<Inst>` and `end: Id<Inst>` representing a contiguous range of instructions. Derive `Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize`
- [x] 1.4 Define `Ref` enum in `pax/src/pix/inst.rs` — variants: `Inst(Id<Inst>)`, predefined type constants (`TyU8`, `TyU16`, `TyU32`, `TyU64`, `TyI8`, `TyI16`, `TyI32`, `TyI64`, `TyF32`, `TyF64`, `TyBool`, `TyVoid`, `TyType`), predefined value constants (`ValTrue`, `ValFalse`, `ValZero`, `ValOne`, `ValVoid`, `ValUndef`). Derive `Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize`
- [x] 1.5 Define `Inst` enum in `pax/src/pix/inst.rs` with all current instruction variants, each carrying a `span: Span` field: `LitInt { value: i64, span }`, `LitFloat { value: f64, span }`, `LitStr { value: Symbol, span }`, `Add { lhs: Ref, rhs: Ref, span }`, `Sub { lhs: Ref, rhs: Ref, span }`, `Mul { lhs: Ref, rhs: Ref, span }`, `Div { lhs: Ref, rhs: Ref, span }`, `CmpEq { lhs: Ref, rhs: Ref, span }`, `Negate { operand: Ref, span }`, `BoolNot { operand: Ref, span }`, `Block { body: InstRange, span }`, `BlockInline { body: InstRange, span }`, `BreakInline { target: Ref, value: Ref, span }`, `Func { body: InstRange, span }`, `Call { callee: Ref, args: InstRange, span }`, `DeclStruct { body: InstRange, span }`, `DeclVal { name: Symbol, span }`, `DbgStmt { span }`, `ErrTodo { span }`
- [x] 1.6 Define `PixStream` struct in `pax/src/pix/mod.rs` — contains `instructions: MonoVec<Inst>`. Add methods: `push(&mut self, inst: Inst) -> Id<Inst>`, `get(&self, id: Id<Inst>) -> &Inst`, `len(&self) -> usize`, `has_errors(&self) -> bool` (scans for `ErrTodo` or any future `err.*` variants)
- [x] 1.7 Add a compile-time size assertion for `Inst` (e.g., `const _: () = assert!(std::mem::size_of::<Inst>() <= 128);`) to catch unexpected growth early

## 2. PIX Generation (PixGen)

- [x] 2.1 Define `ScopeFrame` enum in `pax/src/pix/gen.rs` with variants: `Namespace { names: IndexMap<Symbol, Id<Inst>> }`, `Block`
- [x] 2.2 Define `PixGen` struct in `pax/src/pix/gen.rs` — fields: `stream: PixStream`, `scopes: Vec<ScopeFrame>`. Constructor `new() -> Self`
- [x] 2.3 Implement top-level entry point: `PixGen::generate(ast: &Mod) -> PixStream` — pushes a `Namespace` scope, emits a `DeclStruct` instruction as the module container, iterates `ast.items`, pops the scope, returns the stream
- [x] 2.4 Implement function lowering: `gen_fun(&mut self, fun: &FunDef) -> Id<Inst>` — emits a `BlockInline` wrapper for the namespace declaration entry, pushes a `Block` scope, lowers the function body via `gen_block`, emits a `Func` instruction with the body `InstRange`, emits a `BreakInline` to yield the func result into the `BlockInline`, pops the scope, registers the function name in the enclosing `Namespace` scope
- [x] 2.5 Implement block lowering: `gen_block(&mut self, block: &BlockStmt) -> InstRange` — records the stream position, lowers each statement, returns the `InstRange` from recorded start to current position
- [x] 2.6 Implement statement lowering: `gen_stmt(&mut self, stmt: &Stmt) -> Id<Inst>` — emits `DbgStmt` before each statement, dispatches to `gen_expr_stmt` or `gen_block` based on variant
- [x] 2.7 Implement expression lowering: `gen_expr(&mut self, expr: &Expr) -> Ref` — dispatches to `gen_lit`, `gen_name`, `gen_call`, `gen_bin`, `gen_unary`
- [x] 2.8 Implement literal lowering: `gen_lit(&mut self, lit: &LitExpr) -> Ref` — emits `LitInt`, `LitFloat`, or `LitStr` based on `Lit` variant, returns `Ref::Inst(id)`
- [x] 2.9 Implement name lowering: `gen_name(&mut self, name: &Name) -> Ref` — emits `DeclVal` with the `Symbol`, returns `Ref::Inst(id)`
- [x] 2.10 Implement call lowering: `gen_call(&mut self, call: &CallExpr) -> Ref` — lowers callee expression, lowers each argument (contiguously), emits `Call` with callee `Ref` and args `InstRange`, returns `Ref::Inst(id)`
- [x] 2.11 Implement binary expression lowering: `gen_bin(&mut self, bin: &BinExpr) -> Ref` — lowers left, lowers right, emits the appropriate instruction (`Add`, `Sub`, `Mul`, `Div`, `CmpEq`) based on `BinOp`, returns `Ref::Inst(id)`
- [x] 2.12 Implement unary expression lowering: `gen_unary(&mut self, un: &UnExpr) -> Ref` — lowers operand, emits `Negate` or `BoolNot` based on `UnOp`, returns `Ref::Inst(id)`

## 3. Text Format (Display)

- [x] 3.1 Create `pax/src/pix/fmt.rs` with a `PixFmt` struct that holds a reference to the `PixStream` and `Sources` (needed to resolve `Span` to line/column), and an output buffer
- [x] 3.2 Implement top-level formatting: iterate all instructions, identify the root `DeclStruct`, and render its body with namespace declaration labels
- [x] 3.3 Implement per-instruction formatting: render `%N = tag(operands) at LINE:COL` for each instruction, using dotted tag names (`lit.int`, `decl.struct`, `block.inline`, `break.inline`, `cmp.eq`, `bool.not`, `dbg.stmt`, `err.todo`, etc.)
- [x] 3.4 Implement `Ref` formatting: `Ref::Inst(id)` renders as `%N`, predefined types render as `@ty.name` (e.g., `@ty.u32`), predefined values render as `@val.name` (e.g., `@val.true`)
- [x] 3.5 Implement block body indentation: instructions within a block/func body are indented 2 spaces per nesting level, enclosed in `{...}`
- [x] 3.6 Implement declaration labels: namespace entries within `DeclStruct` are rendered as `name: %N = instruction(...)` with the declaration's `Symbol` as the label
- [x] 3.7 Implement sub-body labeling for `func` instruction: `body={...}` format
- [x] 3.8 Implement source location annotations: append `at LINE:COL` to each instruction line by resolving the instruction's `Span.start` through `Sources`

## 4. CLI Integration

- [x] 4.1 Add `PIX` variant to the `output_kinds!` macro in `pax/src/output.rs`: `PIX => "pix"`
- [x] 4.2 Integrate PIX generation into the compilation pipeline in `pax/src/driver.rs`: after parsing the AST, call `PixGen::generate(&ast)` to produce the `PixStream`
- [x] 4.3 When `OutputKind::PIX` is enabled, format the `PixStream` via `PixFmt` and write to `<name>.pix` using `session.outputs().create_with_extension("pix")`
- [x] 4.4 When `has_errors()` is true on the stream, emit compiler diagnostics for each `ErrTodo` instruction using its span, and skip codegen

## 5. Testing

- [x] 5.1 Create test input files in `pax/tests/testdata/pix/` covering: empty module, single function with empty body, function with expression statement, function with nested call, function with binary/unary expressions, multiple functions
- [x] 5.2 Create a PIX snapshot test in `pax/tests/pix.rs` using `insta::glob!` to discover `testdata/pix/*.pax` files, generate PIX via `PixGen`, format via `PixFmt`, and compare with `assert_snapshot!`
- [x] 5.3 Add unit tests in `pax/src/pix/gen.rs` for scope chain push/pop behavior and name registration in namespace scopes
- [x] 5.4 Add unit tests in `pax/src/pix/inst.rs` for `InstRange` construction, `Ref` display, and `PixStream::has_errors()`
- [x] 5.5 Verify `cargo test` passes and `cargo clippy` reports no warnings

## 6. Documentation

- [x] 6.1 Update `docs/ARCHITECTURE.md` to reflect the corrected pipeline: AST → PIX (untyped) → semantic analysis → codegen. Remove the incorrect description of PIX as a typed IR after type checking
- [x] 6.2 Add doc comments (`///`) to all public types and methods in `pax/src/pix/`
