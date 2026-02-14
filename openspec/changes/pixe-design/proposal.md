## Why

The compiler pipeline currently has a gap between PIX (untyped, symbolic IR with all declarations) and Cranelift codegen. Today, codegen bypasses PIX entirely and operates on the AST directly — a temporary scaffold that cannot scale to support type checking, comptime evaluation, or semantic analysis. We need PIXe — a distinct intermediate representation produced by evaluating PIX. PIXe is its own IR: typed, SSA-based, with explicit ownership semantics. It serves as the single input to both a future borrow checker and Cranelift codegen, closing the pipeline gap and enabling the rest of the compiler to be built.

## What Changes

- **New IR**: Introduce PIXe as a standalone intermediate representation living in its own module (`pax/src/pixe/`). PIXe is not an extension of PIX — it is a distinct IR with its own instruction set, type system, and design goals. It is produced by evaluating PIX but shares no data structures with it.
- **PIX evaluator**: A new compiler stage walks the PIX stream starting from exported roots (e.g., `fun main()`), resolves symbolic names to SSA references, resolves types, evaluates comptime-evaluable instructions, and emits PIXe instructions for everything that must execute at runtime. This evaluator is the bridge between the two representations.
- **Hybrid SSA with ownership operations**: PIXe uses SSA form (each value defined exactly once) augmented with explicit `move`, `borrow`, and `drop` operations as first-class instructions. These carry ownership semantics for a future borrow checker but are no-ops for codegen in Phase 1.
- **Explicit types and lifetimes**: Every PIXe value carries its resolved type. PIX's three literal types (`Int`, `Float`, `String`) are coerced to explicit runtime types: `Int` and `Float` coerce to the annotated primitive type (e.g., `i32`, `f64`), and `String` coerces to `*u8` (immutable raw pointer, C-style string). No type inference — all types must be explicitly annotated. Every borrow carries a named lifetime. No inference happens at the PIXe level — all resolution occurs during evaluation.
- **Reachability pruning**: PIXe contains only code reachable from root declarations. Unreferenced functions and types from PIX are absent.
- **Comptime evaluation**: Instructions that can be fully evaluated at compile time produce comptime values and emit zero PIXe instructions. Comptime results used at runtime appear as constants.
- **PIX input requirements**: PIX will need additions to carry type information (function parameter/return types, let bindings with type annotations) so the evaluator has sufficient information to produce typed PIXe output. These are changes to PIX as an input format, not PIXe concerns.
- **Type annotation syntax**: The source language gains `name: type` annotation syntax (Rust-style) for function parameters, return types, and `let` bindings. Initially supports primitive types (`u8`–`u64`, `i8`–`i64`, `f32`, `f64`, `bool`) and raw pointers (`*Type`, `*mut Type`). This feeds through the parser and AST into PIX, providing the type information the evaluator needs.
- **Codegen migration**: The existing AST-based codegen scaffold will be replaced by PIXe-consuming codegen, where PIXe instructions map nearly 1:1 to Cranelift IR.

## Capabilities

### New Capabilities

- `type-annotations`: Source-level type annotation syntax for function parameters, return types, and `let` bindings using `name: type` syntax. Supported types are the primitive types (`u8`–`u64`, `i8`–`i64`, `f32`, `f64`, `bool`) and raw pointers (`*Type`, `*mut Type`). Covers parsing, AST representation, and PIX lowering of type annotations.
- `pixe-ir`: The PIXe intermediate representation — its own instruction set, data structures, SSA value model, type system, ownership operations (move/borrow/drop), lifetime representation, and comptime value embedding. PIX literal types coerce to resolved runtime types: `Int`/`Float` to annotated primitives, `String` to `*u8`. Distinct from PIX.
- `pixe-gen`: The PIX evaluator that produces PIXe — walking PIX from roots, resolving symbolic names to SSA references, resolving types, evaluating comptime, emitting ownership operations from scope analysis, and reachability pruning. This is the bridge between the two IRs.
- `pixe-text-format`: Human-readable text format for PIXe — rendering typed SSA instructions, ownership operations, lifetime annotations, and function signatures for debugging and testing.

### Modified Capabilities

- `pix-ir`: PIX needs new instructions or fields to represent type annotations on function parameters, return types, and let bindings — carrying the information from the new `type-annotations` syntax down to the evaluator.
- `pix-gen`: PIX generation from the AST needs to emit the type annotation information into the PIX stream.

## Impact

- **`pax/src/pixe/`**: New module for the PIXe IR, evaluator, and text formatter. This is a standalone module with its own types — it does not extend or modify `pax/src/pix/`.
- **Parser and AST**: The tokenizer, parser, and AST gain support for type annotation syntax (`name: type`) on function parameters, return types, and `let` bindings, including primitive types and raw pointer types.
- **`pax/src/pix/`**: The PIX instruction set (`inst.rs`) gains type annotation representation so it can carry parsed type information to the evaluator. PIX generation (`lower.rs`) emits this information.
- **`pax/src/codegen/`**: The current AST-consuming codegen (`context.rs`) will eventually be rewritten to consume PIXe instead. This is a follow-on change, not part of this one — but the PIXe design must support near-1:1 Cranelift translation.
- **`pax/src/driver.rs`**: The compilation pipeline gains a new stage: PIX → PIXe evaluation, inserted between PIX generation and codegen.
- **Testing**: New golden tests for PIXe text output. Existing PIX golden tests may need updates if the PIX instruction set changes.
- **Future dependencies**: The borrow checker (Phase 2) will consume PIXe and validate ownership operations. The `unsafe` block system (Phase 3) will selectively skip borrow checking on PIXe scopes.
