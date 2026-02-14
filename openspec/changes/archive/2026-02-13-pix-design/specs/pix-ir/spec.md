## ADDED Requirements

### Requirement: PIX stream structure

A PIX stream SHALL be a single flat array of instructions for a given input file. Each instruction SHALL be identified by its zero-based index in the stream. Instructions SHALL reference other instructions by index, creating implicit hierarchy over the flat structure.

#### Scenario: Single-file compilation produces one PIX stream

- **WHEN** a single `.pax` source file is compiled
- **THEN** the compiler produces exactly one PIX stream containing all instructions for that file

#### Scenario: Instructions are addressable by index

- **WHEN** a PIX stream contains N instructions
- **THEN** each instruction is addressable by an index from 0 to N-1
- **AND** any instruction MAY reference other instructions by their index

### Requirement: Instructions are Rust enum variants

Each PIX instruction SHALL be a variant of a Rust enum. Each variant SHALL carry its operands as named fields. Variable-length operands (such as block bodies or argument lists) SHALL use an `InstRange` type representing a contiguous start/end pair of instruction indexes, since PixGen's recursive descent naturally emits these sequences contiguously in the stream. The instruction enum is the single source of truth for what data each instruction carries.

#### Scenario: Instruction with fixed operands

- **WHEN** an `add` instruction is created
- **THEN** it is represented as an enum variant with named fields for its two operands (e.g., `Add { lhs: Ref, rhs: Ref }`)

#### Scenario: Instruction with variable-length body

- **WHEN** a `block` instruction is created with 5 body instructions
- **THEN** it is represented as an enum variant with a field holding a contiguous range of instruction indexes (e.g., `Block { body: InstRange }`)

### Requirement: Instruction references

Instruction operands that reference values SHALL use a `Ref` type that is a Rust enum encoding either a predefined constant or an instruction index. Predefined constants SHALL include at minimum: primitive type values (`u8`, `u16`, `u32`, `u64`, `i8`, `i16`, `i32`, `i64`, `f32`, `f64`, `bool`, `void`, `type`), and common literal values (`true`, `false`, `zero`, `one`).

#### Scenario: Predefined type reference costs no instruction

- **WHEN** an instruction operand references the type `u32`
- **THEN** the operand is a predefined `Ref` variant
- **AND** no additional instruction is emitted for the type

#### Scenario: Instruction result reference

- **WHEN** instruction at index 5 produces a value
- **AND** instruction at index 8 uses that value as an operand
- **THEN** instruction 8's operand is a `Ref` variant encoding instruction index 5

### Requirement: PIX is untyped

PIX instructions SHALL NOT carry resolved type information. Types in PIX are values — they flow through the same `Ref` system as runtime values. Type resolution happens during semantic analysis, not during PIX generation. This is necessary because types can be the result of comptime evaluation.

#### Scenario: Type references use predefined Ref constants

- **WHEN** an instruction operand references a built-in type like `u32`
- **THEN** it uses a predefined `Ref` variant (e.g., `Ref::TyU32`) rather than carrying resolved type metadata

### Requirement: Scope preservation through blocks

PIX SHALL preserve lexical scope structure through `block` instructions. A `block` instruction defines a scope and contains a contiguous range of body instruction indexes (`InstRange`). Nested blocks create nested scopes.

#### Scenario: Nested blocks create nested scopes

- **WHEN** Pax source contains a function with an inner block `{ { stmt1; } stmt2; }`
- **THEN** PIX emits a `block` for the outer scope and a nested `block` for the inner scope
- **AND** instructions from the inner block are not visible in the outer block's instruction range

### Requirement: Namespace declarations use symbolic references

Namespace-level declarations (e.g., module-level functions) SHALL be referenced by name (using `Symbol`), not by instruction index. This enables future comptime evaluation and incremental compilation without invalidating PIX for sibling declarations. Currently, functions are the only namespace-level declarations.

#### Scenario: Module-level function reference by name

- **WHEN** function `foo` calls function `bar` (both at module level)
- **THEN** PIX emits a `decl.val("bar")` instruction using a `Symbol`
- **AND** `"bar"` is NOT resolved to an instruction index in the PIX stream

### Requirement: Core instruction categories

The PIX instruction set currently includes the following categories, covering the constructs supported by the current AST:

1. **Literals**: `lit.int`, `lit.float`, `lit.str`
2. **Arithmetic**: `add`, `sub`, `mul`, `div`, `negate`
3. **Comparison**: `cmp.eq`
4. **Logic**: `bool.not`
5. **Blocks**: `block`, `block.inline`, `break.inline`
6. **Functions**: `func`, `call`
7. **Declarations**: `decl.struct` (module container), `decl.val` (namespace name reference)
8. **Debug**: `dbg.stmt`
9. **Errors**: `err.todo` (placeholder for unsupported or not-yet-implemented AST nodes; additional `err.*` instructions may be added as needed)

The following prefixes are reserved for future instruction categories as the language grows:

- `ty.*` — type construction (e.g., arrays, pointers, optionals)
- `br.*` — conditional/unconditional branching
- `comptime.*` — comptime evaluation support
- `decl.*` — additional declaration types (enums, unions, etc.)
- `cmp.*` — additional comparison operations (lt, gt, lte, gte, neq)
- `dbg.*` — additional debug instructions

This list is a starting point; the instruction set will grow as more language features are implemented.

#### Scenario: Arithmetic expression lowered to instructions

- **WHEN** Pax source contains `a + b * c` where `a`, `b`, `c` are function calls
- **THEN** PIX emits instructions to evaluate `a`, `b`, `c`, then `mul`(b, c) -> temp, then `add`(a, temp) -> result
- **AND** each instruction references its operands by `Ref`

#### Scenario: Function definition lowered to func instruction

- **WHEN** Pax source contains `fun greet() { @println("hello"); }`
- **THEN** PIX emits a `func` instruction containing a body sub-body with the function's block instructions

### Requirement: Source location tracking

Every PIX instruction SHALL carry source location information sufficient to map back to the original source code, using the existing `Span` type from the `sources` module.

#### Scenario: Error during semantic analysis references source location

- **WHEN** semantic analysis encounters a type error at a PIX instruction
- **THEN** the instruction's source location maps back to the original Pax source line and column
- **AND** the compiler can produce an error message pointing to the relevant source code

### Requirement: Error instructions invalidate the stream

Any PIX instruction with the `err.*` prefix (e.g., `err.todo`) indicates that the stream contains an unresolvable problem introduced during PIX generation. A PIX stream containing one or more `err.*` instructions SHALL be considered invalid for further compilation. Downstream passes (semantic analysis, codegen) SHALL check for the presence of error instructions and refuse to proceed if any are found.

#### Scenario: Unsupported AST node produces err.todo

- **WHEN** PixGen encounters an AST node it does not yet support
- **THEN** it emits an `err.todo` instruction with the span of the unsupported node
- **AND** continues generating PIX for the remaining AST nodes

#### Scenario: Error instructions prevent codegen

- **WHEN** a PIX stream contains one or more `err.*` instructions
- **THEN** the compiler SHALL NOT proceed to codegen for that stream
- **AND** the compiler reports diagnostics derived from the error instructions' spans and metadata

### Requirement: Debug statement boundaries

PIX SHOULD include `dbg.stmt` instructions to mark source statement boundaries. These instructions carry no operands beyond their source `Span` and produce no value. They exist solely to inform debuggers where to place step breakpoints. `dbg.stmt` instructions SHALL be emitted at the beginning of each source-level statement.

#### Scenario: Statement boundary marked for debugger

- **WHEN** PixGen lowers an expression statement `foo(1 + 2);`
- **THEN** a `dbg.stmt` instruction is emitted before the instructions for the expression
- **AND** the `dbg.stmt` carries the span of the full statement

#### Scenario: dbg.stmt has no effect on values

- **WHEN** a `dbg.stmt` instruction appears in a PIX stream
- **THEN** it produces no value and is not referenced by other instructions
