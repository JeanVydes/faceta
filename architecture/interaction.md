# Input and interaction

Physical input, accessibility, inspection commands and headless actions converge at the canonical semantic dispatcher (`ActionRequest` admitted through the runtime).

Platform hosts normalize external events. The portable router (`faceta-core::input::Router`) owns common hover, press, focus, capture and editing intent.

Validate node identity, enabled state, focus scope, modal restrictions and authorization at admission or application as required.

No adapter independently implements application-specific behavior.

Preserve coherent selection, scrolling, focus and modal lifecycle across backend transitions.

## Event vocabulary

Every host normalizes into `InputEvent`: key press and release, committed text, preedit, pointer move, press and release, scroll, window focus, and resize. A host maps its native events into this vocabulary; it does not add its own action semantics.
