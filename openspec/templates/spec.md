## ADDED Requirements

### Requirement: <NAME>
The system SHALL <BEHAVIOUR>.

#### Scenario: <HAPPY PATH>
- **WHEN** <ACTION>
- **THEN** <RESULT>
- **E2E**: <SCENARIO-ID> (<playwright | maestro | appium>; <android | ios | both>)

#### Scenario: <REFUSAL>
- **WHEN** <INVALID ACTION OR WRONG ROLE>
- **THEN** the system refuses with <STATUS> `<code>` "<MESSAGE>" and changes nothing
- **E2E**: <SCENARIO-ID>
