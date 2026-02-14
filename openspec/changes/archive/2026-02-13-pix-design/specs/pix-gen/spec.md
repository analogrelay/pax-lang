## ADDED Requirements

### Requirement: PixGen traverses AST to produce a PIX stream

The PIX generator (PixGen) SHALL accept a parsed AST (`Mod`) and produce a complete PIX stream for that file. PixGen SHALL traverse the AST recursively, emitting PIX instructions for each AST node. The output SHALL be a valid PIX stream as defined by the `pix-ir` spec.

#### Scenario: Complete file lowering

- **WHEN** a `.pax` file is parsed into an AST `Mod` with multiple top-level function items
- **THEN** PixGen produces a single PIX stream containing instructions for all functions
- **AND** the stream begins with a top-level `decl.struct` container instruction whose body contains all top-level declarations

### Requirement: Scope chain during generation

PixGen SHALL maintain a scope chain during AST traversal. The scope chain SHALL consist of scope frames pushed and popped as blocks, functions, and the module container are entered and exited. Scope types SHALL include at minimum:

1. **Namespace scope**: For the module-level container. Declarations are tracked by name (`Symbol`). Currently only functions are namespace-level declarations.
2. **Block scope**: Tracks the current block's contiguous instruction range.

Additional scope types (local value, local pointer) will be added when the AST supports let bindings and mutable variables.

#### Scenario: Scope frames are popped at block end

- **WHEN** PixGen exits a block `{ ... }`
- **THEN** all scope frames pushed within that block are popped

### Requirement: Namespace resolution

When PixGen encounters an identifier reference (a `Name` AST node), it SHALL emit a `decl.val` instruction carrying the name as a `Symbol`, deferring resolution to semantic analysis. Currently all name references are namespace-level since the AST has no local bindings.

#### Scenario: Module-level function call emits decl.val

- **WHEN** PixGen encounters a call to `bar()` inside function `foo`, and `bar` is a module-level function
- **THEN** PixGen emits `decl.val("bar")`
- **AND** the `call` instruction uses the `Ref` from `decl.val` as its callee

### Requirement: Function lowering

PixGen SHALL lower function definitions (`FunDef` AST nodes) into `func` PIX instructions. Currently, functions have no parameters or return type annotations, so the `func` instruction contains only a body sub-body with the function's block instructions.

#### Scenario: Simple function

- **WHEN** PixGen encounters `fun greet() { ... }`
- **THEN** PIX emits a `func` instruction with a body sub-body containing the block's instructions

### Requirement: Expression lowering

PixGen SHALL lower expressions by recursively emitting instructions for sub-expressions first (operands), then emitting the operation instruction referencing the sub-expression results. This naturally produces a topologically-ordered instruction stream where every instruction's operands precede it.

#### Scenario: Binary expression ordering

- **WHEN** PixGen lowers `a + b`
- **THEN** instructions for `a` are emitted first, then instructions for `b`, then an `add` instruction referencing both results

#### Scenario: Unary expression

- **WHEN** PixGen lowers `-x`
- **THEN** instructions for `x` are emitted first, then a `negate` instruction referencing the result

#### Scenario: Nested call expression

- **WHEN** PixGen lowers `foo(bar(1), 2)`
- **THEN** instructions are emitted in order: `lit.int(1)`, `decl.val("bar")`, `call(bar, [1])`, `lit.int(2)`, `decl.val("foo")`, `call(foo, [bar_result, 2])`

### Requirement: Unsupported AST node lowering

When PixGen encounters an AST node that it does not yet implement lowering for, it SHALL emit an `err.todo` instruction with the span of the unsupported node and continue generating PIX for the remaining AST. This allows incremental development of PixGen without requiring all AST node types to be handled before any PIX output can be produced.

#### Scenario: Unsupported expression emits err.todo

- **WHEN** PixGen encounters an expression node type it has not yet implemented
- **THEN** PIX emits an `err.todo` instruction with the span of the unsupported expression
- **AND** PixGen continues processing subsequent statements and declarations

#### Scenario: err.todo does not halt generation

- **WHEN** a function body contains both supported and unsupported nodes
- **THEN** PixGen emits valid instructions for the supported nodes and `err.todo` for the unsupported nodes
- **AND** the resulting PIX stream is structurally complete but ineligible for codegen

### Requirement: Debug statement emission

PixGen SHOULD emit a `dbg.stmt` instruction at the beginning of each source-level statement before emitting the statement's own instructions. This marks statement boundaries for debugger step behavior.

#### Scenario: Statement preceded by dbg.stmt

- **WHEN** PixGen lowers an expression statement `foo(42);`
- **THEN** a `dbg.stmt` instruction is emitted first, carrying the span of the statement
- **AND** the instructions for the call expression follow after it

#### Scenario: Block with multiple statements

- **WHEN** PixGen lowers a block `{ a(); b(); c(); }`
- **THEN** each statement is preceded by its own `dbg.stmt` instruction
