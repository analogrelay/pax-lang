## Why

The Pax compiler currently goes directly from AST to Cranelift IR, with no intermediate representation. The previous PIX implementation was removed during a rewrite. To support Pax's comptime evaluation model — where types are first-class comptime values and generic monomorphisation happens through parameterized types — the compiler needs an intermediate representation that sits between the AST and code generation, serving as the input to comptime/semantic analysis rather than its output.

## What Changes

- **BREAKING**: Revise the compiler pipeline model. The current ARCHITECTURE.md describes PIX as a typed IR placed *after* a separate type-checking phase. This proposal replaces that with an untyped, scoped PIX that is the *input* to semantic analysis (Sema), where type resolution and comptime evaluation happen together — matching Zig's proven AstGen→ZIR→Sema→AIR architecture.
- Add PIX as a flat, indexed instruction stream IR generated per-file from the AST
- PIX preserves scope structure and keeps namespace-level name references symbolic (string-based), since full resolution depends on comptime evaluation
- PIX resolves local variable references eagerly to instruction indexes during generation
- PIX represents types as first-class values flowing through the same instruction/reference system as runtime values
- Define a human-readable text format for PIX that shows instruction indexes, operand references, and implied hierarchy through indentation of block bodies
- Add `--emit pix` support to `paxc` for debugging and inspection
- Establish the instruction set covering: declarations, scope/block structure, literals, arithmetic/logic, control flow, function definitions, type construction, comptime blocks, and builtin operations

## Capabilities

### New Capabilities

- `pix-ir`: The PIX intermediate representation — instruction set design, data structures, flat instruction stream encoding, and the rules for scope representation and instruction cross-referencing
- `pix-gen`: AST-to-PIX lowering (AstGen equivalent) — traversing the AST, managing scope chains during generation, resolving local names eagerly, emitting namespace references symbolically, and producing a valid PIX instruction stream
- `pix-text-format`: Human-readable text format for PIX — serialization of instruction streams showing indexes, operand references, block hierarchy through indentation, and source location annotations

### Modified Capabilities

_None. No existing specs to modify._

## Impact

- **Compiler pipeline**: Inserts a new phase between parsing and codegen. The existing direct AST→Cranelift path in `codegen/` will eventually be replaced by PIX→Sema→Cranelift, but can coexist during development.
- **ARCHITECTURE.md**: Needs revision to reflect the corrected pipeline model (untyped PIX before Sema, not typed PIX after type checking).
- **Core crate (`pax`)**: New `pix/` module with instruction definitions, builder/generator, and text formatter.
- **CLI (`paxc`)**: New `--emit pix` output kind.
- **Testing**: New snapshot tests comparing PIX text output against baselines for sample programs.
- **Dependencies**: No new external crates expected — PIX uses the existing `Symbol`/`Span`/`MonoVec`/`Id<T>` infrastructure.
