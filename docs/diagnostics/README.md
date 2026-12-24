# Diagnostic Codes

Every diagnostic of Vogon has a stable code. `E` codes are errors, `W` codes
warnings that the `lints` of the manifest can configure.

- [E0001](E0001.md): Manifest missing or invalid
- [E0002](E0002.md): Unsupported format version
- [E0003](E0003.md): YAML syntax error
- [E0004](E0004.md): Unknown field, missing field or wrong type
- [E0005](E0005.md): Description file not found
- [E0006](E0006.md): Invalid id format
- [E0101](E0101.md): Unresolved reference
- [E0102](E0102.md): Duplicate id
- [E0103](E0103.md): Reference to an element of the wrong kind
- [E0104](E0104.md): Task or activity contained by more than one parent
- [E0105](E0105.md): Unknown dependency alias
- [E0106](E0106.md): Cycle in dependencies
- [E0201](E0201.md): Cycle in forward links
- [E0202](E0202.md): Forward link between non-sibling elements
- [E0203](E0203.md): Feedback or rework link to an element that is not upstream
- [E0301](E0301.md): Task without a responsible role
- [E0302](E0302.md): Role holding more than one letter on a task
- [E0303](E0303.md): `support` used with the RACI model
- [E0401](E0401.md): Approved element referencing a draft or review element
- [E0501](E0501.md): Tailoring operation targeting an element absent from the base process
- [E0502](E0502.md): Removed or replaced element still linked
- [E0503](E0503.md): Cycle in `extends`
- [E0504](E0504.md): Several operations targeting the same element
- [W0101](W0101.md): Library element never referenced
- [W0102](W0102.md): Task or activity not contained by any process
- [W0201](W0201.md): Task consuming a work product that no upstream task produces
- [W0202](W0202.md): Work product produced but never consumed
- [W0401](W0401.md): Reference to a deprecated element
