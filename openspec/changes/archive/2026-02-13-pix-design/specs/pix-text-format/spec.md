## ADDED Requirements

### Requirement: Text format shows instruction indexes

The PIX text format SHALL display each instruction prefixed with its index in the stream, formatted as `%N` where `N` is the zero-based instruction index. This prefix SHALL appear at the start of every instruction line, making instruction cross-references unambiguous.

#### Scenario: Instructions displayed with index prefix

- **WHEN** a PIX stream with 3 instructions is rendered as text
- **THEN** the output contains lines starting with `%0 = ...`, `%1 = ...`, `%2 = ...`

### Requirement: Dot-delimited instruction tag hierarchy

Instruction tags SHALL use `.` (dot) to express categorical hierarchy. This groups related instructions visually and distinguishes the tag namespace from operand identifiers (which use `_` for word separation). Examples:

- Declarations: `decl.struct`, `decl.enum`, `decl.union`, `decl.ref`, `decl.val`
- Blocks: `block`, `block.inline`, `block.comptime`
- Breaks: `break`, `break.inline`
- Branching: `br.cond`, `br.cond_inline`
- Literals: `lit.int`, `lit.float`, `lit.str`
- Type construction: `ty.array`, `ty.ptr`, `ty.optional`, `ty.error_union`
- Debug: `dbg.stmt`
- Errors: `err.todo`

Operand names and sub-body labels SHALL continue to use `_` for multi-word identifiers (e.g., `ret_ty`, `elem_ptr`).

#### Scenario: Struct declaration uses dotted tag

- **WHEN** a PIX stream contains a struct declaration instruction
- **THEN** the text format shows `%N = decl.struct(...)`

#### Scenario: Inline break uses dotted tag

- **WHEN** a PIX stream contains an inline break instruction
- **THEN** the text format shows `%N = break.inline(%target, %value)`

#### Scenario: Operand names use underscores

- **WHEN** a `func` instruction has a return type sub-body
- **THEN** the sub-body label is `ret_ty`, not `ret.ty`

### Requirement: Operand references use consistent notation

Instruction operand references SHALL use the following notation:

- **Instruction references**: `%N` where `N` is the instruction index (e.g., `%5`)
- **Predefined constant references**: `@group.name` where `group` categorizes the constant and `name` identifies it. Groups:
  - `@ty.*` for type constants: `@ty.u8`, `@ty.u16`, `@ty.u32`, `@ty.u64`, `@ty.i8`, `@ty.i16`, `@ty.i32`, `@ty.i64`, `@ty.f32`, `@ty.f64`, `@ty.bool`, `@ty.void`, `@ty.type`
  - `@val.*` for value constants: `@val.true`, `@val.false`, `@val.zero`, `@val.one`, `@val.void`, `@val.undef`
- **String references**: Quoted string literals inline (e.g., `"foo"`)

#### Scenario: Operand referencing another instruction

- **WHEN** an `add` instruction at index 5 references operands at indexes 3 and 4
- **THEN** the text output shows `%5 = add(%3, %4)`

#### Scenario: Operand referencing a predefined type

- **WHEN** a `param` instruction references the `i32` type
- **THEN** the text output shows the operand as `@ty.i32`

#### Scenario: Predefined boolean constant

- **WHEN** an instruction references the boolean value `true`
- **THEN** the text output shows the operand as `@val.true`

### Requirement: Block hierarchy shown through indentation

Block body instructions SHALL be displayed indented within braces `{}` under their containing block instruction. This visually represents the scope hierarchy implied by instruction cross-references, even though the underlying stream is flat. Indentation SHALL use 2 spaces per nesting level.

#### Scenario: Function body indented within func

- **WHEN** a `func` instruction at index 0 has a body containing instructions at indexes 1-4
- **THEN** the text output shows:

  ```
  %0 = func(ret_ty={
    %1 = break.inline(%0, @ty.void)
  }, body={
    %2 = dbg_stmt(1, 5)
    %3 = lit.str("hello")
    %4 = builtin_call("println", [%3])
  }) at 1:1
  ```

#### Scenario: Nested blocks indented further

- **WHEN** a block at index 2 is nested inside a block at index 0
- **THEN** the inner block's body is indented 2 additional spaces relative to the outer block

### Requirement: Source location annotations use at keyword

Each instruction line SHALL include a source location annotation at the end, separated from the instruction by the `at` keyword, formatted as `at LINE:COL`. This maps the instruction back to the source code position that generated it.

#### Scenario: Instruction with source location

- **WHEN** a `lit.str("hello")` instruction was generated from source at line 3, column 15
- **THEN** the text output shows `%N = lit.str("hello") at 3:15`

#### Scenario: Location annotation does not affect parsing

- **WHEN** the text format is used for display/debugging
- **THEN** source location annotations appear after the instruction's closing parenthesis, separated by ` at `

### Requirement: Top-level container instruction

The PIX text format for a file SHALL begin with a top-level container instruction (the module-level declaration container) whose body lists all file-level declarations. Each declaration SHALL be displayed as a named entry within the container.

#### Scenario: Module with two functions

- **WHEN** a file contains functions `main` and `helper`
- **THEN** the text format shows:

  ```
  %0 = decl.struct({
    export main: %1 = block.inline({
      %2 = func(...)
      %3 = break.inline(%1, %2)
    }) at 1:1
    helper: %4 = block.inline({
      %5 = func(...)
      %6 = break.inline(%4, %5)
    }) at 5:1
  })
  ```

### Requirement: Declaration labels

Namespace declarations within containers SHALL be displayed with their name as a label before the instruction. The format SHALL be `name: %N = instruction(...)`. This makes it easy to identify which declaration corresponds to which instruction without reading the string bytes pool.

#### Scenario: Named declaration with label

- **WHEN** a module contains `fun main() { ... }`
- **THEN** the text format shows the declaration with label `main:` preceding its instruction

### Requirement: Sub-body labeling

Instructions with multiple sub-bodies (e.g., `func` with `ret_ty` and `body`, `br.cond` with `then` and `else`) SHALL label each sub-body with its role. Sub-bodies SHALL be formatted as `label={...}` within the instruction's arguments.

#### Scenario: Function with labeled sub-bodies

- **WHEN** a `func` instruction has a return type sub-body and a body sub-body
- **THEN** the text format shows `func(ret_ty={...}, body={...})`

#### Scenario: Conditional branch with labeled branches

- **WHEN** a `br.cond` instruction has condition, then-body, and else-body
- **THEN** the text format shows `br.cond(%cond, then={...}, else={...})`

### Requirement: Compact literal display

Literal instructions SHALL display their values inline in a human-readable form, using dotted tag names:

- Integer literals: `lit.int(42)`, `lit.int(-1)`
- Float literals: `lit.float(3.14)`
- String literals: `lit.str("hello world")` with standard escape sequences

#### Scenario: Integer literal display

- **WHEN** a PIX stream contains an integer literal instruction with value 42
- **THEN** the text format shows `%N = lit.int(42)`

#### Scenario: String literal with escapes

- **WHEN** a PIX stream contains a string literal instruction with value containing a newline
- **THEN** the text format shows `%N = lit.str("hello\nworld")`

### Requirement: Emit via --emit pix CLI flag

The `paxc` CLI SHALL accept `--emit pix` to output the PIX text format for a given input file. The output SHALL be written to a file with the `.pix` extension in the output directory. This integrates with the existing `OutputKind` / `Outputs` infrastructure.

#### Scenario: CLI emits PIX text

- **WHEN** the user runs `paxc input.pax --emit pix`
- **THEN** the compiler produces `input.pix` containing the PIX text format for the file

#### Scenario: PIX output coexists with other outputs

- **WHEN** the user runs `paxc input.pax --emit pix --emit ast`
- **THEN** both `input.pix` and `input.ron` (AST) are produced
