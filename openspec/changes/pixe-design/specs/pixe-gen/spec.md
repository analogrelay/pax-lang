## ADDED Requirements

### Requirement: Evaluator reads PIX and produces a PIXe module

The PIX evaluator SHALL accept a `PixStream` and a set of root declarations (e.g., `main`) and produce a `PixeModule`. The `PixeModule` contains a function table (each reachable function as a separate per-function instruction stream keyed by `Id<Func>`) and an export table (mapping function IDs to externally-visible names). The evaluator is the sole bridge between PIX and PIXe — it reads only the PIX stream as input and does not require access to the AST or source code.

#### Scenario: Evaluator produces PIXe module from PIX

- **WHEN** a valid PIX stream with a `main` function is evaluated
- **THEN** the evaluator produces a PIXe module whose function table contains typed, resolved instruction streams for all functions reachable from `main`
- **AND** the export table maps `main`'s function ID to the name `"main"`

#### Scenario: Evaluator does not access AST

- **WHEN** the evaluator runs
- **THEN** its only input is the `PixStream` (and configuration such as root names)
- **AND** it does not reference the AST or source text

### Requirement: Reachability from roots

The evaluator SHALL start from declared root functions (e.g., `main`) and recursively process only reachable code. Functions, types, and constants that are never referenced from a root SHALL produce no PIXe instructions.

#### Scenario: Unreachable function is excluded

- **WHEN** source defines `main` and `unused`, where `main` does not call `unused`
- **THEN** the PIXe module's function table contains no entry for `unused`

#### Scenario: Transitive reachability

- **WHEN** `main` calls `foo`, and `foo` calls `bar`
- **THEN** the PIXe module's function table contains entries for `main`, `foo`, and `bar`

### Requirement: Symbolic name resolution

The evaluator SHALL resolve PIX `DeclVal` instructions (symbolic name references) to concrete PIXe references. Module-level declarations are resolved to their `Id<Func>` in the PIXe function table. Local variables (from `Alloc` slots) are resolved to their PIXe SSA values within the current function's instruction stream.

#### Scenario: Function call resolved to function ID

- **WHEN** PIX contains `decl.val("helper")` as a callee in a `call` instruction
- **AND** `helper` is a module-level function
- **THEN** the evaluator resolves it to `helper`'s `Id<Func>` in the PIXe function table

#### Scenario: Local variable resolved to SSA value

- **WHEN** PIX contains an `Alloc` for `x` and a `Copy`/`Move` from that slot, followed by references to the result
- **THEN** the evaluator resolves these to the corresponding PIXe SSA values

### Requirement: Type resolution from annotations

The evaluator SHALL resolve type annotations from PIX into concrete PIXe types. Function parameter types, return types, and `Alloc` slot types in PIX are mapped to PIXe `Type` enum values. The evaluator SHALL reject programs where required type annotations are missing.

#### Scenario: Parameter type resolved

- **WHEN** PIX contains a function with parameter `a` annotated as type `i32`
- **THEN** the evaluator produces a PIXe parameter with type `Type::I32`

#### Scenario: Missing type annotation is an error

- **WHEN** PIX contains an `Alloc` slot without a type annotation
- **THEN** the evaluator produces an error (no type inference in this phase)

### Requirement: Literal type coercion

The evaluator SHALL coerce PIX literal types to resolved PIXe types based on context:

- `LitInt` coerces to the annotated integer type; the value MUST fit in the target type
- `LitFloat` coerces to the annotated float type (`F32` or `F64`)
- `LitStr` coerces to `Ptr(U8)` — immutable raw pointer to u8 (C-style string)

#### Scenario: Integer literal coerced to annotated type

- **WHEN** PIX contains `LitInt { value: 42 }` in a context annotated as `u8`
- **THEN** the evaluator produces `%n:u8 = const 42`

#### Scenario: Integer literal overflow is an error

- **WHEN** PIX contains `LitInt { value: 256 }` in a context annotated as `u8`
- **THEN** the evaluator produces an error because 256 does not fit in `u8`

#### Scenario: String literal becomes *u8

- **WHEN** PIX contains `LitStr { value: "hello" }`
- **THEN** the evaluator produces a constant of type `*u8` pointing to the string data in the data section

### Requirement: Comptime evaluation

The evaluator SHALL evaluate PIX instruction sequences that can be fully computed at compile time. Comptime evaluation produces constant values and emits zero PIXe instructions for the evaluation itself. If a comptime result is used at runtime, it appears as a constant instruction in PIXe.

#### Scenario: Constant arithmetic folded at comptime

- **WHEN** PIX contains `LitInt(2)`, `LitInt(3)`, `Add(%0, %1)` where both operands are comptime-known
- **THEN** the evaluator computes `5` at compile time
- **AND** emits `%n:i32 = const 5` (a single constant) instead of three instructions

#### Scenario: Comptime does not permit heap allocation

- **WHEN** comptime evaluation encounters an operation that would require heap allocation
- **THEN** the evaluator produces an error

### Requirement: Ownership operation emission

The evaluator SHALL emit `move`, `borrow`, and `drop` instructions in PIXe based on scope analysis and usage patterns. These operations are emitted from the start (Phase 1) even though the borrow checker is not yet implemented.

#### Scenario: Variable goes out of scope

- **WHEN** an `Alloc` slot's scope ends
- **THEN** the evaluator emits a `drop` instruction for that slot's value

#### Scenario: Value passed to function by move

- **WHEN** a value is passed as an owned parameter to a function call
- **THEN** the evaluator emits a `move` instruction before the call

### Requirement: Lifetime assignment

The evaluator SHALL assign named lifetimes to borrows based on scope structure. Each borrow receives a lifetime corresponding to the scope in which it is created. Lifetime relationships (outlives constraints) are derived from the nesting of scopes.

#### Scenario: Borrow gets scope-based lifetime

- **WHEN** the evaluator creates a shared borrow of a variable inside a block
- **THEN** the borrow carries a named lifetime derived from that block's scope

### Requirement: Error handling during evaluation

The evaluator SHALL produce diagnostic errors with source spans when it encounters:

- Unresolved symbolic references (name not found)
- Missing type annotations (required in this phase)
- Type mismatches (operand types don't match)
- Integer literal overflow (value doesn't fit in target type)
- PIX streams containing `err.*` instructions (refuse to evaluate)

#### Scenario: Unresolved name produces error

- **WHEN** PIX contains `decl.val("nonexistent")` and no declaration with that name exists
- **THEN** the evaluator produces an error with the span of the `decl.val` instruction

#### Scenario: PIX with errors is rejected

- **WHEN** the evaluator receives a PIX stream containing `err.todo` instructions
- **THEN** it refuses to evaluate and reports that the PIX stream contains errors
