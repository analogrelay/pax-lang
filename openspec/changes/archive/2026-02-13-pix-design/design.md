## Context

The Pax compiler currently goes directly from AST to Cranelift IR with no intermediate representation. A previous PIX implementation was removed during a rewrite. The existing `ARCHITECTURE.md` incorrectly describes PIX as a *typed* IR placed *after* a separate type-checking phase. This design corrects that model: PIX is an **untyped** IR that serves as the *input* to semantic analysis, where type resolution and comptime evaluation happen together.

The compiler already has infrastructure that PIX will build on: `MonoVec<T>` with typed `Id<T>` indexes for arena-style storage, `Symbol` for interned strings, and `Span` for source locations. The AST is minimal (functions, expressions, basic statements) but the PIX instruction set must be designed with room for the full language: let bindings, type annotations, control flow, structs/enums, comptime blocks, and generics.

## Goals / Non-Goals

**Goals:**

- Define the in-memory representation for PIX instructions, streams, and references
- Define how PixGen traverses the AST and manages scope during lowering
- Define a human-readable text format for debugging and snapshot testing
- Integrate with existing infrastructure (`MonoVec`, `Symbol`, `Span`, `Compilation`)
- Enable future semantic analysis to consume PIX without requiring changes to the PIX layer
- Support `--emit pix` in the `paxc` CLI for inspection

**Non-Goals:**

- Implementing semantic analysis, comptime evaluation, or the Cranelift backend
- Optimizing PIX for memory density or cache performance (premature at this stage)
- Supporting incremental/partial PIX generation (future concern)
- Defining the complete final instruction set — the initial set covers current AST capabilities plus the known-needed comptime/type constructs, and will grow organically

## Decisions

### Decision 1: Idiomatic Rust enum for instructions, not a flat tag+data layout

**Choice:** Each PIX instruction is a variant of a single `Inst` enum with named fields. Variable-length data (block bodies, argument lists) uses `InstRange` — a contiguous start/end pair of instruction indexes — since PixGen's recursive descent naturally emits these sequences contiguously in the stream.

**Alternatives considered:**

- *Three-array layout* (tag array + data array + extra array with packed u32 slots): Maximizes cache density and minimizes memory per instruction. Rejected because it sacrifices type safety, readability, and debuggability for performance we don't need yet.
- *Trait objects / boxed instruction types*: Would allow open extension but adds indirection, prevents pattern matching, and complicates serialization.

**Rationale:** A Rust enum gives us exhaustive pattern matching, named fields, compiler-enforced variant handling, and easy `Debug`/`Serialize` derives. If profiling later shows PIX memory is a bottleneck, we can migrate to a denser layout without changing the semantic model.

### Decision 2: `Ref` as an enum encoding predefined constants or instruction indexes

**Choice:** `Ref` is a Rust enum with two classes of variants:

- `Ref::Inst(Id<Inst>)` — reference to an instruction by its index in the stream
- `Ref::TyU8`, `Ref::TyU16`, ..., `Ref::TyBool`, `Ref::TyVoid`, `Ref::TyType` — predefined type constants
- `Ref::ValTrue`, `Ref::ValFalse`, `Ref::ValZero`, `Ref::ValOne`, `Ref::ValVoid`, `Ref::ValUndef` — predefined value constants

**Alternatives considered:**

- *Encoding constants as special instruction indexes* (e.g., indexes 0-31 are reserved): Saves an enum discriminant but makes instruction indexing error-prone and requires offset arithmetic everywhere, again this can be optimized in later.
- *Separate `TypeRef` and `ValueRef` types*: Would add type safety between type-position and value-position references but PIX is untyped by design — types and values flow through the same system, so splitting would fight the core design.

**Rationale:** An explicit enum is clear, exhaustive, and trivially extensible. Predefined constants avoid emitting instructions for common types (`u32`, `bool`, `void`) and values (`true`, `false`), keeping streams compact. Since `Ref` will appear in nearly every instruction field, it should be `Copy` and small — the enum with an `Id<Inst>` (4 bytes) as its largest variant will be 8 bytes or less with discriminant.

### Decision 3: Store PIX stream in `MonoVec<Inst>` using existing `Id<T>` indexes

**Choice:** A PIX stream for one file is a `PixStream` struct containing a `MonoVec<Inst>` for instructions. Instructions reference each other via `Id<Inst>` (wrapped in `Ref::Inst`). The `MonoVec` provides append-only semantics and stable indexes.

**Alternatives considered:**

- *Plain `Vec<Inst>` with `usize` indexes*: Works but loses type safety — a raw `usize` could accidentally index the wrong collection. `Id<Inst>` is phantom-typed to prevent this.
- *Arena allocation with pointers*: Adds lifetime complexity and prevents serialization. Index-based references are simpler for an IR that will be traversed by later compiler passes.

**Rationale:** `MonoVec<T>` already exists in the codebase, is tested, and provides exactly the semantics PIX needs: append-only growth with stable `Id<T>` handles. This is zero new infrastructure.

### Decision 4: Scope chain as a stack of enum-typed frames in PixGen

**Choice:** PixGen maintains a `Vec<ScopeFrame>` where `ScopeFrame` is an enum with variants:

- `Namespace { names: IndexMap<Symbol, Id<Inst>> }` — module-level and container scopes
- `LocalValue { name: Symbol, ref: Ref }` — immutable binding (const, let)
- `LocalPointer { name: Symbol, alloc: Ref }` — mutable binding (let mut)
- `Block { body: InstRange, is_comptime: bool }` — tracks current block's instruction range

Name resolution walks the stack top-to-bottom. Local bindings resolve eagerly to their `Ref`. If the walk reaches a `Namespace` frame without finding the name, PixGen emits a `decl.val` or `decl.ref` instruction with the symbolic name, deferring resolution to semantic analysis.

**Alternatives considered:**

- *Single hashmap per scope level*: Simpler but loses the distinction between value/pointer bindings, which matters for generating `load` vs direct-reference instructions.
- *Interleaved scope frames on a single scope object*: Would work but the stack-of-frames model naturally supports push/pop at block boundaries and makes shadowing trivial (later bindings are found first in the walk).

**Rationale:** The scope chain directly mirrors the semantic model described in the pix-gen spec. Each frame type captures exactly the information needed for its resolution strategy. The stack naturally handles nesting and shadowing.

### Decision 5: Every instruction carries a `Span` inline

**Choice:** Every `Inst` enum variant includes a `span: Span` field. The `Span` type from `pax/src/sources/` is used directly — no indirection or separate span table.

**Alternatives considered:**

- *Parallel span array* (index-aligned with instruction array): Saves space per instruction when spans aren't needed, but adds complexity and splits related data across two arrays.
- *Optional spans*: Adds `Option` overhead and complicates error reporting — every instruction should be traceable.

**Rationale:** `Span` is `Copy` and 24 bytes. Since this is the first implementation and diagnostics quality is critical for a new language, every instruction must be traceable to source. The inline approach is simpler and matches how the AST already handles spans. If memory becomes a concern later, we can split to a parallel array without semantic changes.

### Decision 6: Text format with dotted tag hierarchy and grouped predefined constants

**Choice:** The text format uses:

- `%N` for instruction indexes
- Dotted tag names: `decl.struct`, `lit.int`, `block.inline`, `br.cond`, `ty.array`, `cmp.eq`, etc.
- Grouped predefined constants: `@ty.u32`, `@ty.i32`, `@val.true`, `@val.false`, `@val.void`
- `at LINE:COL` for source locations
- 2-space indentation for block body hierarchy
- `label={...}` for sub-bodies within instructions

**Alternatives considered:**

- *Alternative format conventions*: Functional but less readable. Pax should have its own identity.
- *S-expression format*: Easy to parse but harder for humans to scan — the imperative instruction-stream format better reflects PIX's sequential nature.

**Rationale:** The dotted hierarchy visually groups related instructions (all `decl.*` together, all `ty.*` together) while the `_` convention for operand names (`ret_ty`, `field_ptr`) keeps the two namespaces distinct. The `@ty.*`/`@val.*` grouping for predefined constants is more readable than a flat namespace. The `at` keyword for source locations reads naturally in English.

### Decision 7: Module structure as `pax/src/pix/` with separate submodules

**Choice:** The PIX implementation lives in `pax/src/pix/` with:

- `mod.rs` — Public API, `PixStream` type, re-exports
- `inst.rs` — `Inst` enum definition and `Ref` type
- `gen.rs` — `PixGen` struct and AST-to-PIX lowering logic
- `fmt.rs` — Text format serialization (`Display` impl or dedicated formatter)

**Alternatives considered:**

- *Single file*: Would quickly become unwieldy as the instruction set grows.
- *Separate crate*: Premature — PIX needs direct access to `Symbol`, `Span`, `MonoVec`, and AST types from the `pax` crate.

**Rationale:** Matches the existing crate organization pattern (e.g., `ast/` has `mod.rs` and `nodes.rs`). Keeps each concern in a focused file while sharing the crate's infrastructure types.

### Decision 8: PixGen produces instructions in topological order

**Choice:** PixGen emits instructions by recursively lowering sub-expressions before their containing expressions. This naturally produces a topologically-ordered stream where every instruction's operands precede it in the stream (have lower indexes). No explicit topological sort pass is needed.

**Alternatives considered:**

- *Two-pass generation* (collect then sort): Unnecessary complexity — recursive descent naturally produces the right order.
- *Allow forward references*: Would require semantic analysis to handle unresolved instruction references, adding complexity for no benefit at the instruction level. (Namespace-level forward references are handled separately via symbolic `decl.val`/`decl.ref`.)

**Rationale:** This is a direct consequence of the recursive lowering approach. It simplifies downstream analysis because when processing instruction N, all instructions 0..N-1 are already available.

## Risks / Trade-offs

**[Memory overhead of Rust enums]** → The `Inst` enum will be sized to its largest variant. If some variants are much larger than others (e.g., `func` with multiple `InstRange` fields vs `add` with two `Ref` fields), there will be wasted space per instruction. → *Mitigation*: Monitor with `std::mem::size_of::<Inst>()` during development. If the size exceeds ~128 bytes, consider boxing large variants or extracting data to auxiliary storage. This is an optimization concern, not a correctness concern. Note that using `InstRange` (two `Id<Inst>` values = 8 bytes) instead of `Vec` (24 bytes) already keeps variants compact.

**[Instruction set will evolve significantly]** → The initial instruction set covers current AST capabilities plus anticipated comptime/type constructs, but new language features will require new instructions. Every new variant changes the `Inst` enum. → *Mitigation*: This is expected and acceptable. Rust's exhaustive match checking ensures all consumers are updated when variants are added. The enum approach makes this a compile error, not a runtime bug.

**[Scope chain correctness for complex nesting]** → The scope chain model must handle nested functions, comptime blocks inside runtime blocks, shadowing across block boundaries, and namespace-local interactions correctly. Edge cases may surface during implementation. → *Mitigation*: Write targeted unit tests for scope resolution edge cases before implementing the full lowering. The spec documents the expected behavior for shadowing, namespace fallthrough, and ambiguous references.

**[Text format is not round-trippable]** → The text format is designed for human inspection and snapshot tests, not as a serialization format. There is no parser for it. → *Mitigation*: This is intentional — the text format is a debugging aid. If a machine-readable serialization is needed later (e.g., for caching), a binary format would be more appropriate.

**[ARCHITECTURE.md is out of date]** → The current `ARCHITECTURE.md` describes a pipeline where PIX comes *after* type checking. This design contradicts that. → *Mitigation*: Update `ARCHITECTURE.md` as part of the implementation tasks to reflect the corrected pipeline: AST → PIX (untyped) → semantic analysis (type resolution + comptime) → codegen.

## Resolved Questions

1. **Inst enum size budget**: No fixed budget. The enum is allowed to grow unbounded for now. Size concerns will be reviewed and addressed later if profiling indicates a problem.

2. **Error recovery during PixGen**: Minimal error recovery. When PixGen encounters an unsupported AST node, it emits an `err.todo` instruction (with the `err.` prefix for categorization). Other `err.*` instructions can be added as needed. The presence of any `err.*` instruction makes the entire PIX stream ineligible for further codegen — downstream passes must check for error instructions before proceeding.

3. **Debug statement instructions**: Debug statement boundaries SHOULD be included, using `dbg.stmt` instructions. The `dbg.` prefix categorizes this and future debug-related instructions (e.g., `dbg.scope`, `dbg.var` if needed later).
