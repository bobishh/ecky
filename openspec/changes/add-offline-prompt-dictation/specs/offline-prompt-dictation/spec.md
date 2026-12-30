## ADDED Requirements

### Requirement: Obtain a compatible language pack

Ecky SHALL show the selected language, download size and installation state before downloading speech assets. It SHALL activate only complete, verified packs and support local removal.

#### Scenario: Multiple languages use one download
- **GIVEN** the English, Russian and Ukrainian pack is installed
- **WHEN** the designer changes the speech language from en-US to ru-RU while offline
- **THEN** the next recording uses Russian without fetching the same pack again

#### Scenario: Installation cannot complete
- **GIVEN** a download is interrupted, corrupt or incompatible
- **WHEN** the designer opens Dialogue
- **THEN** the previous valid pack remains usable, the incomplete pack stays inactive and retry is available without losing typed text

### Requirement: Dictate an editable prompt locally

Ecky SHALL allow local dictation in editable Generate and provider prompts without credentials or network access once the pack is installed. It SHALL keep audio in memory and release it after completion or cancellation.

#### Scenario: Continue beyond a minute
- **GIVEN** local dictation in an editable prompt
- **WHEN** the designer speaks for 65 seconds
- **THEN** words appear before release and continue changing past 30 and 60 seconds
- **AND** confirmed words appear once and every correction replaces the unstable suffix

#### Scenario: Release while audio is pending
- **WHEN** the designer releases Dictate with queued samples
- **THEN** Ecky drains them in order and finishes the same session exactly once
- **AND** submission stays disabled until the corrected text is appended as one undoable edit with selection preserved
- **AND** nothing is submitted automatically

#### Scenario: Release audio resources
- **WHEN** recognition succeeds, fails, overloads, loses its context or is cancelled
- **THEN** capture stops and queued audio and session memory are released without retaining recordings in files, storage, logs or retry queues
- **AND** the installed pack and typed text remain available
- **AND** an overloaded attempt reports an error instead of returning truncated speech

#### Scenario: Upgrade from a remote dictation preference
- **GIVEN** saved voice settings selecting a remote engine and Ukrainian
- **WHEN** the designer opens and saves the settings
- **THEN** the language and CAD provider remain unchanged and the obsolete engine field disappears
- **AND** Dictate uses TinyASR exclusively, with no audio upload command available

#### Scenario: Correct a dimension before sending
- **GIVEN** a draft containing "Bracket" and an installed pack with the network disabled
- **WHEN** the designer holds the microphone, says "make two holes 6.5 millimeters wide" and releases it
- **THEN** the recognized text appears once after "Bracket" and can be edited before sending
- **AND** no provider receives a request, no CAD version is created and no recording is saved

#### Scenario: Microphone or recognition fails
- **WHEN** permission is denied, the recording contains silence or decoding fails
- **THEN** Ecky releases the microphone, preserves the draft and offers an actionable local recovery without invoking remote speech

### Requirement: Keep results in their original draft

Ecky SHALL accept at most one completion for a current recording and SHALL discard invalidated attempts.

#### Scenario: A late result arrives after navigation
- **GIVEN** recognition began in thread A
- **WHEN** the designer switches to B and back to A before the result arrives
- **THEN** neither draft changes and no stale result is persisted

#### Scenario: Typing continues during recognition
- **WHEN** the designer adds text in the same draft before recognition completes
- **THEN** Ecky retains those edits and appends the result only once even if completion is delivered twice

### Requirement: Separate dictation from live voice

Ecky SHALL distinguish local dictation from remote voice sessions and SHALL prevent simultaneous microphone capture.

#### Scenario: Dictate while using Codex or Antigravity
- **GIVEN** an editable provider prompt with no live call
- **WHEN** the designer chooses local dictation
- **THEN** only the draft changes and no live voice session starts

#### Scenario: A call owns the microphone
- **WHEN** a provider voice session is connecting or active
- **THEN** local recording is unavailable until the session releases the microphone
