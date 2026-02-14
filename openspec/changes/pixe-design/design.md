## Context

The Pax compiler pipeline is: Source → Tokenizer → Parser → AST → PIX (untyped) → ??? → Cranelift → Object file → Linker. The "???" is the gap this design fills. Today, the Cranelift codegen scaffolding bypasses PIX entirely and consumes the AST directly — it can only handle string literals and `@println` calls.

PIX is an untyped, symbolic instruction stream. It preserves all declarations from the source, uses symbolic `DeclVal` references for names, and has no type information on values. It was designed as the *input* to semantic analysis, not the output.

PIXe is a distinct IR produced by evaluating PIX. Where PIX is "what the programmer wrote" (untyped, symbolic, complete), PIXe is "what the machine will execute" (typed, resolved, reachable-only). PIXe is its own representation in its own module — it does not extend PIX or share data structures with it.

The compiler already has infrastructure PIXe will use: `MonoVec<T>` with typed `Id<T>` indexes, `Symbol` for interned strings, and `Span` for source locations. PIX has 19 instruction variants across 9 categories, stored in a `PixStream` backed by `MonoVec<Inst>`.

Currently PIX has no type annotations. Functions are `Func { body: InstRange, span }` with no parameter or return type information. There are no `let` bindings. PIX's three literal kinds (`LitInt`, `LitFloat`, `LitStr`) carry values but no target types. Before PIXe can be generated, PIX must gain type annotation support — this is a prerequisite change to PIX as an input format.

## Goals / Non-Goals

**Goals:**

- Define PIXe as a standalone IR with its own instruction set, type representation, and module structure
- Design the PIX evaluator that bridges PIX → PIXe: name resolution, type resolution, comptime evaluation, reachability pruning
- Define type annotation syntax (`name: type`) for the source language, covering function parameters, return types, and `let` bindings
- Specify ownership operations (`move`, `borrow`, `drop`) as first-class PIXe instructions, designed for a future borrow checker but initially no-ops for codegen
- Specify how PIX literal types (`Int`, `Float`, `String`) coerce to resolved runtime types in PIXe
- Define a human-readable text format for PIXe for debugging and snapshot testing
- Ensure PIXe maps nearly 1:1 to Cranelift IR so codegen is a straightforward translation

**Non-Goals:**

- Implementing the borrow checker (Phase 2 — PIXe ownership ops are emitted but not validated)
- Implementing `unsafe` blocks (Phase 3)
- User-defined types (structs, enums) — only primitive types and raw pointers for now
- Type inference — all types must be explicitly annotated in this phase
- Reference types (`&T`, `&mut T`) — only raw pointers (`*T`, `*mut T`) initially
- Optimizing PIXe for memory density or cache performance
- Rewriting codegen to consume PIXe (follow-on change — but the design must support it)
- Supporting generic functions or parametric polymorphism

## Decisions

### Decision 1: PIXe is a separate IR in its own module, not an extension of PIX

**Choice:** PIXe lives in `pax/src/pixe/` with its own `Inst` enum, value reference type, and module storage. It shares no data structures with `pax/src/pix/`. The evaluator in `pax/src/pixe/eval.rs` (or similar) reads a `PixStream` and produces a `PixeModule` — a table of per-function instruction streams plus an export table for externally-visible names.

**Alternatives considered:**

- *Annotating PIX in-place* (adding type fields to existing `pix::Inst` variants): Would couple the two representations, making it impossible to evolve them independently. PIX needs to stay untyped and symbolic for its role as input to evaluation.
- *Adding a "typed" mode to `PixStream`*: Same coupling problem. The two IRs have fundamentally different invariants (PIX: all declarations, untyped, symbolic; PIXe: reachable-only, typed, resolved).

**Rationale:** PIXe has different design goals than PIX. PIX preserves everything the programmer wrote; PIXe contains only what the machine will execute. Separate modules with separate types makes this boundary explicit and lets each IR evolve independently. The evaluator is the well-defined bridge between them.

### Decision 2: Hybrid SSA with explicit ownership operations

**Choice:** PIXe values are SSA — each `%n` is defined exactly once. Ownership semantics are expressed as explicit instructions layered onto SSA:

| Operation | Semantics |
|-----------|-----------|
| `move %n` | Transfer ownership of `%n`, invalidating it (unless Copy type) |
| `borrow %n, shared` | Create `&T` — no exclusive borrows or moves while live |
| `borrow %n, exclusive` | Create `&mut T` — no other borrows or moves while live |
| `drop %n` | End lifetime, run destructor if Drop |

These are first-class instructions in PIXe, emitted by the evaluator based on scope analysis. In Phase 1, codegen ignores them (move = no-op or copy, borrow = address-of, drop = no-op or destructor call). The borrow checker (Phase 2) validates them.

**Alternatives considered:**

- *Pure SSA without ownership ops*: Would require reconstructing ownership information in a separate pass later, duplicating work the evaluator already does during scope analysis.
- *Graph-based IR with ownership edges*: More expressive but harder to serialize, harder to map to Cranelift, and unnecessary when the ownership rules are simple enough to encode as instructions.
- *Defer ownership ops entirely until Phase 2*: Would mean redesigning PIXe later to add them. Designing them in from the start is low-cost (they're just instructions) and avoids a future rewrite.

**Rationale:** Ownership-as-instructions is the simplest encoding that preserves full ownership information for the borrow checker while being trivially ignorable by codegen. It keeps PIXe as a flat instruction stream (no graph edges, no side tables) which simplifies every consumer.

### Decision 3: PIXe type representation — enum of concrete types, not a type instruction stream

**Choice:** PIXe types are represented as a Rust enum (`pixe::Type` or similar) with variants for each concrete type:

- Primitive integers: `U8`, `U16`, `U32`, `U64`, `I8`, `I16`, `I32`, `I64`
- Primitive floats: `F32`, `F64`
- `Bool`
- `Void`
- Raw pointers: `Ptr(Box<Type>)` for `*T`, `PtrMut(Box<Type>)` for `*mut T`

Every PIXe instruction that produces a value carries its resolved `Type`. There are no type variables, no inference, no generics at the PIXe level.

**Alternatives considered:**

- *Using PIX's `Ref` system for types* (type references as instruction indexes): Would couple PIXe to PIX's untyped reference model. PIXe needs resolved concrete types, not references to type-producing instructions.
- *String-based type names*: Fragile, no exhaustive matching, poor performance.
- *Reusing Cranelift types directly*: Would couple PIXe to the backend. PIXe needs to represent language-level types (raw pointers with mutability) that don't map 1:1 to Cranelift's type system.

**Rationale:** A concrete type enum is simple, exhaustive, and extensible. When user-defined types arrive later, new variants can be added (e.g., `Struct(StructId)`, `Enum(EnumId)`). The enum is small enough to be `Copy` for the primitive cases; pointer types use `Box` for the pointee type but this is a small indirection.

### Decision 4: Type annotation syntax uses `name: type` (Rust-style)

**Choice:** Type annotations in source code use colon syntax:

```
fun add(a: i32, b: i32) -> i32 {
    a + b
}

let x: u64 = 42;
let ptr: *u8 = @get_string();
let mptr: *mut i32 = @alloc();
```

Function parameters use `name: type`. Return types use `-> type`. Let bindings use `let name: type = expr`. Raw pointers use `*Type` (immutable) and `*mut Type` (mutable).

**Alternatives considered:**

- *Go-style `name type`* (no colon): Harder to parse unambiguously, especially with complex types.
- *ML-style `name : type`* (with mandatory space): Equivalent semantically; the colon-without-space style is more familiar to Rust/TypeScript developers.
- *C-style `type name`*: Fights the left-to-right reading of "this name has this type" and makes complex types (pointers, arrays) harder to read.

**Rationale:** Pax's design philosophy cites Rust as a primary influence. `name: type` is familiar to the target audience, parses unambiguously, and reads naturally. Raw pointer syntax `*T` / `*mut T` mirrors Rust directly.

### Decision 5: PIX literal type coercion rules

**Choice:** PIX has three literal types (`LitInt`, `LitFloat`, `LitStr`). The evaluator coerces them to PIXe types as follows:

| PIX Literal | PIXe Type | Rule |
|-------------|-----------|------|
| `LitInt { value }` | Annotated integer type (e.g., `I32`, `U64`) | Value must fit in the target type; error otherwise |
| `LitFloat { value }` | Annotated float type (`F32` or `F64`) | Standard float coercion |
| `LitStr { value }` | `Ptr(U8)` — i.e., `*u8` | Always becomes an immutable raw pointer to a C-style string in the data section |

There is no implicit type inference. If a literal is used where a type annotation exists, the annotation determines the PIXe type. If no annotation is present, it is an error (in this phase — inference may be added later).

**Alternatives considered:**

- *Default types for unnannotated literals* (e.g., `i32` for int, `f64` for float): Would introduce implicit inference, which this phase explicitly avoids.
- *String as a first-class type*: Premature — there's no string type in the language yet. `*u8` for C-style strings is the pragmatic choice for OS/kernel development.

**Rationale:** Explicit coercion with no inference keeps the evaluator simple and makes type errors obvious. The `*u8` rule for strings matches the target domain (systems programming, C interop) and avoids introducing a string type before the language has one.

### Decision 6: Named lifetimes on borrows, resolved during evaluation

**Choice:** Every `borrow` instruction in PIXe carries a named lifetime (e.g., `'a`, `'b`). Lifetimes are resolved during PIXe generation by the evaluator, based on scope structure and type annotations. There is no lifetime inference at the PIXe level — all lifetime information is explicit.

Function signatures in PIXe include lifetime parameters:

```
fun @example() -> void ['a]:
  %0:String = call @String_new()
  %1:&'a String = borrow %0, shared
```

**Alternatives considered:**

- *Implicit/anonymous lifetimes*: Would require the borrow checker to reconstruct scope information that the evaluator already has. Making lifetimes explicit means the borrow checker is purely a validation pass.
- *No lifetimes until Phase 2*: Would mean retrofitting them later, potentially requiring PIXe redesign.

**Rationale:** Explicit lifetimes from the start mean the borrow checker (Phase 2) is a simple validation pass over existing information, not a lifetime inference engine. The evaluator already has scope information during PIXe generation — encoding it as named lifetimes is cheap. In Phase 1, lifetimes are present but unchecked.

### Decision 7: Reachability — PIXe contains only code reachable from roots

**Choice:** The evaluator starts from exported root declarations (e.g., `fun main()`) and recursively processes only what's reachable. Functions, types, and constants that are never referenced from a root produce no PIXe instructions.

**Alternatives considered:**

- *Emit everything, prune later*: Would produce a larger function table and push pruning to a separate pass.
- *Mark-and-sweep on PIX first*: Would require a PIX analysis pass before evaluation. Since the evaluator already traverses from roots, reachability pruning is free.

**Rationale:** Dead code elimination at the PIXe generation stage is essentially free — the evaluator naturally only visits reachable code. This keeps PIXe minimal and means codegen never sees dead code.

### Decision 8: Comptime evaluation produces constants, not PIXe instructions

**Choice:** When the evaluator encounters a PIX instruction sequence that can be fully evaluated at compile time (e.g., `2 + 3`, a comptime function call), it evaluates it and records the result as a comptime value. No PIXe instructions are emitted for the evaluation. If the comptime result is used at runtime, it appears in PIXe as a constant (e.g., `%5:i32 = const 5`).

Comptime does not permit heap allocation. All comptime values are derived from literals and produce static values.

**Alternatives considered:**

- *Emit PIXe for comptime, then optimize away*: Would emit instructions that are immediately dead, creating unnecessary work for downstream passes.
- *Two-pass evaluation* (comptime first, then runtime): Would require separating comptime and runtime contexts. The single-pass approach where the evaluator handles both is simpler.

**Rationale:** Comptime-as-constant-folding during evaluation is the simplest approach and matches Zig's model. The evaluator already interprets PIX — comptime is just "interpret and record the result" instead of "interpret and emit instructions."

### Decision 9: PIXe module structure

**Choice:** PIXe lives in `pax/src/pixe/` with:

- `mod.rs` — Public API, `PixeModule` type (function table + export table), re-exports
- `inst.rs` — `PixeInst` enum (or `Inst` within the `pixe` module), `Type` enum, `Func` type (per-function instruction stream with signature), value references
- `eval.rs` — The PIX evaluator (`PixeGen` / `Evaluator`) that reads `PixStream` and produces `PixeModule`
- `fmt.rs` — Text format serialization for debugging and snapshot tests

The `PixeModule` is the top-level output of PIXe generation. It stores a `MonoVec<Func>` function table where each entry contains a per-function instruction stream (typed SSA instructions, signature, lifetime parameters). A separate export table maps `Id<Func>` → `Symbol` for externally-visible functions. No name mangling is performed in this phase; the export table stores source names directly. Name mangling will be added later to support separate compilation and incremental recompilation.

**Rationale:** Mirrors the `pax/src/pix/` structure for consistency. Each file has a clear single responsibility. The evaluator is the largest component and gets its own file. Organizing PIXe as a table of per-function streams (rather than a single flat instruction stream) reflects that codegen processes one function at a time and enables future incremental recompilation — each function can be independently compiled to an object file.

### Decision 10: Type annotations flow through PIX as new instruction fields

**Choice:** PIX gains type annotation support to carry parsed type information to the evaluator:

- `Func` gains parameter list with types and return type references
- Three new instructions model local variable bindings: `Alloc { name, ty }` creates a named typed local slot, `Move { dst, src }` transfers ownership into a slot, and `Copy { src }` copies a value from a slot. This preserves data flow semantics needed for future borrow checking.
- Type references in PIX use the existing `Ref` system (predefined type constants like `Ref::TyI32`, plus new pointer-type instructions for `*T` / `*mut T`)

The type annotations are part of PIX's role as input to evaluation — PIX itself remains untyped in the sense that it doesn't validate types, it just carries them. The Alloc/Move/Copy model was chosen over a high-level `Let` instruction because it preserves ownership transfer information that would otherwise need to be reconstructed later.

**Alternatives considered:**

- *Separate type annotation side-table on PIX*: Would split related information across two data structures, making the evaluator harder to write.
- *Type annotations only in the AST, not in PIX*: Would require the evaluator to reference both the AST and PIX, defeating the purpose of PIX as the sole input to evaluation.

**Rationale:** Carrying types through PIX keeps the evaluator's input self-contained. The evaluator reads only the `PixStream` — it doesn't need access to the AST or source code. This maintains the clean pipeline boundary.

## Risks / Trade-offs

**[Two separate IR types to maintain]** → PIX and PIXe are distinct representations with independent instruction sets. Changes to the language may require updates to both. → *Mitigation*: This is intentional — the two IRs serve different purposes and evolve at different rates. PIX changes when syntax changes; PIXe changes when runtime semantics change. The evaluator is the bridge and absorbs the impedance mismatch.

**[Ownership operations are dead weight in Phase 1]** → PIXe will emit `move`, `borrow`, and `drop` instructions that codegen ignores. This is code being generated, serialized, and tested that has no runtime effect yet. → *Mitigation*: The cost is minimal (a few extra instructions per function) and the benefit is large — when the borrow checker arrives in Phase 2, PIXe already contains the information it needs. Retrofitting ownership ops later would be a much larger change.

**[No type inference makes the language verbose]** → Every parameter, return type, and local binding requires an explicit type annotation. This is not the final ergonomic state of the language. → *Mitigation*: This is explicitly a Phase 1 constraint. Type inference will be added later. For now, explicit types keep the evaluator simple and make type errors obvious during development of the compiler itself.

**[Comptime evaluation scope is limited initially]** → The initial evaluator will handle constant folding (literal arithmetic) but not comptime function calls, comptime blocks, or type-level computation. → *Mitigation*: The architecture supports full comptime — the evaluator can be extended incrementally. Phase 1 establishes the evaluation framework; comptime capabilities grow over time.

**[PIX instruction set changes are a breaking change for tests]** → Adding type annotations to `Func`, adding `Alloc`/`Move`/`Copy`, and adding pointer type instructions will change PIX golden test baselines. → *Mitigation*: Expected and manageable. Run `PAX_UPDATE_BASELINES=1 cargo test` to update snapshots. The changes are additive (new fields, new instructions) so existing test logic shouldn't need major revision.

**[String-as-`*u8` is lossy]** → Coercing string literals to `*u8` loses length information and null-termination guarantees. → *Mitigation*: This is intentional for the systems programming domain. A proper string type will come later. For now, `*u8` matches C interop needs and the `@println` builtin already works with C-style strings.
