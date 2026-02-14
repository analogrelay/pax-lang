## ADDED Requirements

### Requirement: Typed SSA instruction display

The PIXe text format SHALL display each instruction with its index, result type, and operation. The format SHALL be `%N:type = operation operands` where `N` is the zero-based instruction index within the containing function and `type` is the resolved type of the value. Instruction indexes restart at `%0` for each function.

#### Scenario: Typed instruction display

- **WHEN** a PIXe function contains an addition of two `i32` values at index 5
- **THEN** the text format shows `%5:i32 = add %3, %4`

#### Scenario: Void-typed instruction

- **WHEN** a PIXe instruction produces no value (e.g., `drop`)
- **THEN** the text format shows `drop %1` without a `%N:type =` prefix

### Requirement: Module-level structure display

The PIXe text format SHALL render the module as a sequence of function definitions from the function table. Exported functions (those in the export table) SHALL be marked to distinguish them from internal functions. The text format SHALL render functions in a stable order (e.g., by function table index).

#### Scenario: Exported function is marked

- **WHEN** a PIXe module contains function `main` which appears in the export table
- **THEN** the text format marks it as exported (e.g., `export fun main[@0]() -> void:`)

#### Scenario: Internal function is not marked as exported

- **WHEN** a PIXe module contains function `helper` which does NOT appear in the export table
- **THEN** the text format renders it without the export marker (e.g., `fun helper[@1](a: i32) -> i32:`)

#### Scenario: All functions in the table are rendered

- **WHEN** a PIXe module's function table contains 3 functions
- **THEN** the text format renders all 3 function definitions in order

### Requirement: Function signature display

PIXe functions SHALL display their full signature including name, id (index in the table), parameter names and types, return type, and lifetime parameters.

#### Scenario: Function with parameters and return type

- **WHEN** a PIXe function `add` takes `a: i32, b: i32` and returns `i32`
- **THEN** the text format shows `fun add[@0](a: i32, b: i32) -> i32:`

#### Scenario: Function with lifetime parameters

- **WHEN** a PIXe function has lifetime parameters `'a`
- **THEN** the text format includes them: `fun example[@1]() -> void ['a]:`

### Requirement: Function call display

Function call instructions SHALL display the callee by name (resolved from the function table) AND include the raw function ID.

#### Scenario: Call to named function

- **WHEN** a PIXe function contains a call to function ID 2, which is named `helper` in the function table
- **THEN** the text format shows `%3:i32 = call helper[@2](%1, %2)` (not `call @2(%1, %2)`)

### Requirement: Ownership operation display

Ownership operations SHALL be displayed with their full semantics:

- Move: `%N:type = move %source`
- Shared borrow: `%N:&const['lifetime] type = borrow.const %source`
- Exclusive borrow: `%N:&mut['lifetime] mut type = borrow.mut %source`
- Drop: `drop %source`

#### Scenario: Move instruction display

- **WHEN** a PIXe function contains a move of `%0` producing `%1` of type `String`
- **THEN** the text format shows `%1:String = move %0`

#### Scenario: Shared borrow display

- **WHEN** a PIXe function contains a shared borrow of `%1` with lifetime `'a`
- **THEN** the text format shows `%2:&const['a] i32 = borrow.const %1`

#### Scenario: Drop display

- **WHEN** a PIXe function contains a drop of `%1`
- **THEN** the text format shows `drop %1`

### Requirement: Constant display

Constant instructions SHALL display their type and value inline.

#### Scenario: Integer constant

- **WHEN** a PIXe function contains a constant `i32` with value 42
- **THEN** the text format shows `%0:i32 = const 42`

#### Scenario: String constant as pointer

- **WHEN** a PIXe function contains a string literal constant
- **THEN** the text format shows `%0:*const u8 = const "hello"`

### Requirement: Source location annotations

Each PIXe instruction line SHALL include a source location annotation at the end, using the `at LINE:COL` format, matching the PIX text format convention.

#### Scenario: Instruction with source location

- **WHEN** a PIXe instruction was generated from source at line 5, column 3
- **THEN** the text format shows the instruction followed by `at 5:3`

### Requirement: Emit via --emit pixe CLI flag

The `paxc` CLI SHALL accept `--emit pixe` to output the PIXe text format for a given input file. The output SHALL be written to a file with the `.pixe` extension in the output directory.

#### Scenario: CLI emits PIXe text

- **WHEN** the user runs `paxc input.pax --emit pixe`
- **THEN** the compiler produces `input.pixe` containing the PIXe text format

#### Scenario: PIXe output coexists with other outputs

- **WHEN** the user runs `paxc input.pax --emit pix --emit pixe`
- **THEN** both `input.pix` (PIX text) and `input.pixe` (PIXe text) are produced
