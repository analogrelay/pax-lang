## ADDED Requirements

### Requirement: PIXe is a standalone IR

PIXe SHALL be a distinct intermediate representation in its own module (`pax/src/pixe/`). It SHALL NOT share data structures with PIX (`pax/src/pix/`). PIXe has its own instruction enum, type representation, value reference system, and stream storage. The two IRs are connected only through the evaluator which reads PIX and produces PIXe.

#### Scenario: PIXe types are independent of PIX types

- **WHEN** the PIXe module is compiled
- **THEN** it does not import any types from the `pix` module (except through the evaluator which bridges them)

#### Scenario: PIXe instruction enum is separate from PIX

- **WHEN** PIXe defines its instruction set
- **THEN** it uses its own `Inst` enum (or equivalent) that is distinct from `pix::Inst`

### Requirement: PIXe module structure — function table

The top-level PIXe output SHALL be a `PixeModule` (or equivalent) organized as a table of per-function instruction streams, not a single flat instruction stream. Each function SHALL be identified by a unique `Id<Func>` (or equivalent typed index) and SHALL contain its own flat sequence of typed SSA instructions. The function table SHALL use `MonoVec` (or equivalent arena storage) so that function IDs are stable indexes. Instruction indexes (`%n`) are local to each function.

#### Scenario: PIXe module contains only reachable functions

- **WHEN** source defines functions `main`, `helper`, and `unused`, where `main` calls `helper` but nobody calls `unused`
- **THEN** the PIXe module's function table contains entries for `main` and `helper` only
- **AND** `unused` has no entry in the function table

#### Scenario: Functions are addressable by ID

- **WHEN** a PIXe module contains K reachable functions
- **THEN** each function is addressable by a typed `Id<Func>` index into the function table

#### Scenario: Instructions are addressable by index within a function

- **WHEN** a PIXe function contains N instructions
- **THEN** each instruction is addressable by a typed `Id<Inst>` index local to that function

### Requirement: Export table for externally-visible functions

The PIXe module SHALL include a separate export table that maps function IDs to their externally-visible names (`Symbol`). Only functions that are externally visible (e.g., `main`, or functions marked for export) SHALL appear in the export table. Functions that are reachable but not externally visible (internal helpers called only from other functions) SHALL have entries in the function table but NOT in the export table.

No name mangling is performed in this phase. The export table stores the function's source name directly. Name mangling will be added later to support separate compilation and incremental recompilation (building separate object files per compilation unit).

#### Scenario: Main function appears in export table

- **WHEN** the evaluator processes a program with a `main` function
- **THEN** the export table contains an entry mapping `main`'s function ID to the name `"main"`

#### Scenario: Internal helper is not exported

- **WHEN** `main` calls `helper`, and `helper` is not marked for export
- **THEN** `helper` has an entry in the function table (it is reachable)
- **AND** `helper` does NOT appear in the export table

#### Scenario: Call instructions reference function IDs

- **WHEN** a PIXe function calls another function
- **THEN** the call instruction references the callee by its `Id<Func>` from the function table

### Requirement: SSA value model

Every PIXe instruction that produces a value SHALL define a unique SSA value identified by its instruction index (`%n`) within its containing function. Each value SHALL be defined exactly once within a function. Instructions reference values produced by earlier instructions in the same function via their index. SSA value numbering starts at `%0` for each function independently.

#### Scenario: Value defined once within a function

- **WHEN** instruction `%3` produces a value of type `i32` in function `@add`
- **THEN** no other instruction in `add` defines `%3`
- **AND** later instructions in `add` can reference `%3` as an operand

#### Scenario: Operands reference earlier instructions

- **WHEN** instruction `%5 = add %3, %4` exists
- **THEN** `%3` and `%4` are defined by instructions with indexes less than 5

### Requirement: Explicit types on all values

Every PIXe instruction that produces a value SHALL carry its resolved type. Types are represented as a `Type` enum with variants for each concrete type. No type inference occurs at the PIXe level — all types are resolved during PIXe generation.

#### Scenario: Typed instruction

- **WHEN** the evaluator produces a PIXe addition instruction
- **THEN** the instruction carries its result type (e.g., `%5:i32 = add %3, %4`)

#### Scenario: Type enum covers all supported types

- **WHEN** the PIXe type system is defined
- **THEN** it includes variants for: `U8`, `U16`, `U32`, `U64`, `I8`, `I16`, `I32`, `I64`, `F32`, `F64`, `Bool`, `Void`, `Ptr(Type)` (immutable raw pointer), `PtrMut(Type)` (mutable raw pointer)

### Requirement: Ownership operation — move

PIXe SHALL include a `move` instruction that transfers ownership of a value. For non-Copy types, the source value is invalidated after the move. For Copy types, the source remains valid (the move is semantically a copy).

#### Scenario: Move of non-Copy value

- **WHEN** PIXe contains `%1:String = move %0`
- **THEN** `%0` is considered dead after this instruction (for borrow checker purposes)
- **AND** `%1` holds the value formerly owned by `%0`

#### Scenario: Move of Copy value

- **WHEN** PIXe contains `%1:i32 = move %0` and `i32` is a Copy type
- **THEN** both `%0` and `%1` remain valid after this instruction

### Requirement: Ownership operation — borrow

PIXe SHALL include a `borrow` instruction that creates a reference to a value. Borrows SHALL specify whether they are `shared` or `exclusive`. Each borrow SHALL carry a named lifetime.

#### Scenario: Shared borrow

- **WHEN** PIXe contains `%2:&const['a] i32 = borrow.const %1`
- **THEN** `%2` is a shared reference to `%1` with lifetime `'a`
- **AND** no exclusive borrows or moves of `%1` are permitted while `%2` is live (for borrow checker purposes)

#### Scenario: Exclusive borrow

- **WHEN** PIXe contains `%2:&mut['a] i32 = borrow.mut %1`
- **THEN** `%2` is an exclusive reference to `%1` with lifetime `'a`
- **AND** no other borrows (shared or exclusive) or moves of `%1` are permitted while `%2` is live (for borrow checker purposes)

### Requirement: Ownership operation — drop

PIXe SHALL include a `drop` instruction that ends the lifetime of a value. If the type implements Drop, the destructor SHALL be called. All borrows of the value must have ended before the drop.

#### Scenario: Drop after borrows end

- **WHEN** PIXe contains a sequence: `borrow.const %1`, use the borrow, then `drop %1`
- **THEN** the drop is valid because all borrows of `%1` have ended before the drop point

#### Scenario: Drop of non-Drop type

- **WHEN** PIXe contains `drop %1` and `%1` has type `i32` (no destructor)
- **THEN** the drop instruction marks the end of `%1`'s lifetime but generates no runtime code

### Requirement: Ownership operations are no-ops for Phase 1 codegen

In Phase 1, codegen SHALL treat ownership operations as follows:

- `move`: No-op (or copy for Copy types)
- `borrow.*`: Address-of (stack slot or value reference)
- `drop`: Call destructor if Drop type, otherwise no-op

The borrow checker (Phase 2) will validate these operations. Until then, they are emitted but not enforced.

#### Scenario: Codegen ignores move

- **WHEN** codegen encounters a `move` instruction
- **THEN** it treats it as a no-op or a simple copy depending on the type
- **AND** no ownership validation occurs

### Requirement: Named lifetimes on borrows

Every `borrow` instruction SHALL carry a named lifetime (e.g., `'a`, `'b`). Lifetimes SHALL be resolved during PIXe generation based on scope structure. Function signatures in PIXe SHALL include lifetime parameters.

#### Scenario: Function with lifetime parameter

- **WHEN** the evaluator produces a PIXe function that borrows a parameter
- **THEN** the function signature includes a lifetime parameter list (e.g., `['a]`)
- **AND** the borrow instruction references that lifetime

### Requirement: PIXe core instruction categories

The PIXe instruction set SHALL include at minimum:

1. **Constants**: Typed constant values (integer, float, data pointers for string literals)
2. **Arithmetic**: `add`, `sub`, `mul`, `div` — typed, with result type matching operand types
3. **Comparison**: `cmp.eq` and future comparison operations — producing `Bool` results
4. **Logic**: `negate` (arithmetic), `bool.not` (logical)
5. **Control flow**: Function calls (`call`), return (`ret`)
6. **Ownership**: `move`, `borrow`, `drop`

Additional instruction categories will be added as the language grows.

#### Scenario: Constant instruction

- **WHEN** the evaluator produces a constant from a literal
- **THEN** PIXe emits a typed constant instruction (e.g., `%0:i32 = const 42`)

#### Scenario: Arithmetic preserves types

- **WHEN** PIXe contains `%2:i32 = add %0, %1` where `%0` and `%1` are both `i32`
- **THEN** the result type is `i32`

#### Scenario: Function call references callee by ID

- **WHEN** PIXe contains `%3:*const u8 = call @get_string()`
- **THEN** the call instruction references the callee's `Id<Func>` in the function table and carries the return type of the callee

### Requirement: Source location tracking

Every PIXe instruction SHALL carry source location information (`Span`) sufficient to map back to the original source code, for error reporting and debugging.

#### Scenario: PIXe instruction has source span

- **WHEN** a PIXe instruction is produced from evaluating a PIX instruction
- **THEN** the PIXe instruction carries the source span from the originating PIX instruction
